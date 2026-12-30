# /// script
# requires-python = ">=3.10"
# dependencies = ["pyyaml==6.0.5", "httpx==0.28.1"]
# ///
"""Run a named test API flow and verify its effects with RustGrid MCP."""

import argparse
import asyncio
import json
import os
import re
import shutil
import sys
import uuid
from pathlib import Path

import httpx
import yaml
from run import SuiteLoader, nonempty, require, run, validate_cases

HERE = Path(__file__).resolve().parent
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_-]*")
TOKEN = re.compile(r"\$\{([^{}]+)\}")


def catalog():
    files = {}
    for directory in ("flows", "flows.local"):
        for path in (HERE / directory).glob("*.yaml"):
            require(NAME.fullmatch(path.stem), "invalid flow filename")
            require(path.stem not in files, f"duplicate flow {path.stem}")
            files[path.stem] = path
    return files


class FlowError(Exception):
    pass


def render(value, variables, *, field=None):
    if isinstance(value, list):
        return [render(v, variables) for v in value]
    if isinstance(value, dict):
        return {k: render(v, variables, field=k) for k, v in value.items()}
    if not isinstance(value, str):
        return value

    def resolve(match):
        key = match[1]
        if key.startswith("env."):
            require(field != "sql", "environment variables forbidden in SQL")
            result = os.getenv(key[4:])
            require(nonempty(result), f"missing {key}")
            return result
        require(key in variables, f"unknown variable {key}")
        result = variables[key]
        if field in ("sql", "path"):
            require(NAME.fullmatch(str(result)), "unsafe ID substitution")
        if field == "sql" and not str(result).isdigit():
            require(
                match.start() > 0
                and value[match.start() - 1] == "'"
                and value[match.end() : match.end() + 1] == "'",
                "quote string IDs in SQL",
            )
        return result

    require("${" not in TOKEN.sub("", value), "invalid template")
    match = TOKEN.fullmatch(value)
    if match and field != "sql":
        return resolve(match)
    return TOKEN.sub(lambda m: str(resolve(m)), value)


def validate_step(step, variables):
    fields = {
        "name",
        "method",
        "path",
        "headers",
        "json",
        "status",
        "timeout_s",
        "capture",
        "expect_json",
    }
    require(isinstance(step, dict) and step.keys() <= fields, "invalid step fields")
    require(
        nonempty(step.get("name")) and step["name"].isprintable(), "invalid step name"
    )
    require(
        step.get("method") in {"GET", "POST", "PUT", "PATCH", "DELETE"},
        "invalid method",
    )
    require(
        nonempty(step.get("path"))
        and step["path"].startswith("/")
        and not step["path"].startswith("//"),
        "expected relative API path",
    )
    statuses = step.get("status")
    if not isinstance(statuses, list):
        statuses = [statuses]
    require(
        statuses and all(type(s) is int and 100 <= s <= 599 for s in statuses),
        "expected HTTP status required",
    )
    timeout = step.get("timeout_s", 15)
    require(type(timeout) is int and 1 <= timeout <= 120, "invalid step timeout")
    for field in ("headers", "capture", "expect_json"):
        obj = step.get(field, {})
        require(
            isinstance(obj, dict) and all(nonempty(k) for k in obj), f"invalid {field}"
        )
    require(
        all(isinstance(v, str) for v in step.get("headers", {}).values()),
        "invalid header",
    )
    json.dumps(step, allow_nan=False)
    for key, path in step.get("capture", {}).items():
        require(
            NAME.fullmatch(key) and key not in variables and nonempty(path),
            "invalid capture",
        )
        variables[key] = "1"


def prepare(path, variables):
    flow = yaml.load(path.read_text(encoding="utf-8"), Loader=SuiteLoader)
    require(
        isinstance(flow, dict)
        and set(flow) == {"base_url", "setup", "steps", "assertions", "cleanup"},
        "invalid flow fields",
    )
    base = render(flow["base_url"], variables)
    require(nonempty(base), "missing API origin")
    url = httpx.URL(base)
    require(
        url.scheme in ("http", "https")
        and url.host
        and not url.userinfo
        and url.path == "/"
        and not url.query
        and not url.fragment,
        "invalid API origin",
    )
    known = variables.copy()
    for phase in ("setup", "steps", "cleanup"):
        if phase == "cleanup":
            cases = flow["assertions"]
            require(
                isinstance(cases, list)
                and all(
                    isinstance(c, dict)
                    and nonempty(c.get("name"))
                    and "${" not in c["name"]
                    for c in cases
                ),
                "use static assertion names",
            )
            validate_cases(render(cases, known))
        steps = flow[phase]
        require(
            isinstance(steps, list) and (steps or phase != "steps"), f"invalid {phase}"
        )
        for step in steps:
            require(
                isinstance(step, dict)
                and nonempty(step.get("name"))
                and "${" not in step["name"],
                "use static step names",
            )
            validate_step(render(step, known), known)
    return flow, str(url).rstrip("/")


def lookup(data, path):
    for field in path.split("."):
        if isinstance(data, list) and field.isdigit() and int(field) < len(data):
            data = data[int(field)]
        elif isinstance(data, dict) and field in data:
            data = data[field]
        else:
            raise FlowError("missing response field")
    return data


async def request(client, base, step, variables):
    step = render(step, variables)
    validate_step(step, variables.copy())
    timeout = step.get("timeout_s", 15)
    response = await asyncio.wait_for(
        client.request(
            step["method"],
            base + step["path"],
            headers=step.get("headers"),
            json=step.get("json"),
        ),
        timeout,
    )
    status = step["status"]
    if response.status_code not in (status if isinstance(status, list) else [status]):
        raise FlowError(f"unexpected HTTP {response.status_code}")
    if step.get("capture") or step.get("expect_json"):
        data = response.json()
        for name, path in step.get("capture", {}).items():
            value = lookup(data, path)
            require(type(value) in (str, int) and str(value), "invalid captured value")
            variables[name] = value
        for path, expected in step.get("expect_json", {}).items():
            if json.dumps(lookup(data, path), sort_keys=True) != json.dumps(
                expected, sort_keys=True
            ):
                raise FlowError("response mismatch")


async def execute(flow, base, variables, server):
    async with httpx.AsyncClient(
        trust_env=False, follow_redirects=False, timeout=None
    ) as client:

        async def perform(phase, step):
            label = f"{phase} / {step['name']}"
            try:
                await request(client, base, step, variables)
            except FlowError as exc:
                print(f"FAIL {label} ({exc})")
                return 1
            except (
                httpx.HTTPError,
                httpx.InvalidURL,
                ValueError,
                TypeError,
                OSError,
                asyncio.TimeoutError,
            ):
                print(f"ERROR {label} (request, timeout or invalid data)")
                return 2
            print(f"PASS {label}")
            return 0

        result = 0
        try:
            for phase in ("setup", "steps"):
                for step in flow[phase]:
                    result = await perform(phase, step)
                    if result:
                        break
                if result:
                    break
            if not result:
                cases = validate_cases(render(flow["assertions"], variables))
                result = await run(cases, server)
        finally:
            for step in flow["cleanup"]:
                result = max(result, await perform("cleanup", step))
        return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name", nargs="?")
    parser.add_argument("--list", action="store_true")
    parser.add_argument(
        "--check", action="store_true", help="validate without sending requests"
    )
    args = parser.parse_args()
    try:
        files = catalog()
        if args.list:
            print(*sorted(files), sep="\n")
            return 0
        require(args.name in files, "unknown flow, use --list")
        variables = {"run_id": uuid.uuid4().hex}
        flow, base = prepare(files[args.name], variables)
    except (
        OSError,
        yaml.YAMLError,
        TypeError,
        ValueError,
        RecursionError,
        httpx.InvalidURL,
    ) as exc:
        print(
            "ERROR",
            str(exc) if type(exc) is ValueError else "invalid flow configuration",
        )
        return 2
    if args.check:
        print(f"VALID {args.name}")
        return 0
    server = os.getenv("RUSTGRID_MCP_BIN", "rustgrid-mcp")
    if not shutil.which(server):
        print("ERROR RustGrid MCP executable unavailable")
        return 2
    print(f"RUN {args.name} {variables['run_id']}", flush=True)
    try:
        result = asyncio.run(execute(flow, base, variables, server))
    except (OSError, ValueError, KeyError, TypeError, asyncio.TimeoutError):
        print("ERROR flow data or MCP execution")
        result = 2
    print(f"{['PASS', 'FAIL', 'ERROR'][result]} flow {args.name}")
    return result


if __name__ == "__main__":
    sys.exit(main())
