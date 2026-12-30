# /// script
# requires-python = ">=3.10"
# dependencies = ["pyyaml==6.0.5"]
# ///
"""Run trusted local assertions against the RustGrid MCP stdio server."""

import argparse
import asyncio
import json
import os
import sys
import time
from pathlib import Path

import yaml


class SuiteLoader(yaml.SafeLoader):
    def construct_mapping(self, node, deep=False):
        mapping = super().construct_mapping(node, deep)
        if len(mapping) != len(node.value):
            raise ValueError("duplicate YAML key")
        return mapping


def require(condition, message):
    if not condition:
        raise ValueError(message)


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def load_suite(path):
    return validate_cases(
        yaml.load(path.read_text(encoding="utf-8"), Loader=SuiteLoader)
    )


def validate_cases(cases):
    require(isinstance(cases, list) and cases, "expected a non-empty list")
    names = set()
    for index, case in enumerate(cases, 1):
        prefix = f"case {index}: "
        require(isinstance(case, dict), prefix + "expected a mapping")
        require(
            not case.keys()
            - {
                "name",
                "connection_id",
                "database",
                "sql",
                "key",
                "expect",
                "timeout_s",
            },
            prefix + "unknown field",
        )
        for field in ("name", "connection_id", "database"):
            if field != "database" or field in case:
                require(nonempty(case.get(field)), prefix + "invalid " + field)
        name = case["name"]
        require(
            name.isprintable() and name not in names,
            prefix + "invalid or duplicate name",
        )
        names.add(name)
        require(("sql" in case) != ("key" in case), prefix + "provide sql or key")
        sql = "sql" in case
        require(nonempty(case["sql" if sql else "key"]), prefix + "empty sql or key")
        timeout = case.get("timeout_s", 0)
        require(
            type(timeout) is int and 0 <= timeout <= 120, prefix + "invalid timeout_s"
        )
        expect = case.get("expect")
        allowed = {"scalar", "rows", "row_count"} if sql else {"value"}
        require(
            isinstance(expect, dict) and len(expect) == 1 and expect.keys() <= allowed,
            prefix + "expected one supported assertion",
        )
        kind, value = next(iter(expect.items()))
        if kind == "row_count":
            require(type(value) is int and value >= 0, prefix + "invalid row_count")
        elif kind == "rows":
            require(
                isinstance(value, list)
                and all(
                    isinstance(row, list) and row and len(row) == len(value[0])
                    for row in value
                ),
                prefix + "invalid rows",
            )
        elif kind == "value":
            require(
                value is None or isinstance(value, str),
                prefix + "expected string or null",
            )
        else:
            require(not isinstance(value, (dict, list)), prefix + "invalid scalar")
        json.dumps(value, allow_nan=False)
    return cases


class Client:
    def __init__(self, proc):
        self.proc = proc
        self.seq = 0

    async def send(self, method, params, **extra):
        request = dict(jsonrpc="2.0", method=method, params=params, **extra)
        self.proc.stdin.write(json.dumps(request).encode() + b"\n")
        await self.proc.stdin.drain()

    async def rpc(self, method, params):
        self.seq += 1
        await self.send(method, params, id=self.seq)
        reply = json.loads(await self.proc.stdout.readline())
        require(reply["id"] == self.seq and "error" not in reply, "RPC failed")
        return reply["result"]

    async def initialize(self):
        await self.rpc(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "db-assert", "version": "1"},
            },
        )
        await self.send("notifications/initialized", {})

    async def read(self, case):
        args = {
            k: case[k] for k in ("connection_id", "database", "sql", "key") if k in case
        }
        tool = "query" if "sql" in case else "redis_get"
        reply = await self.rpc("tools/call", {"name": tool, "arguments": args})
        require(reply.get("isError", False) is False, "tool failed")
        data = json.loads(reply["content"][0]["text"])
        require(data["truncated"] is False, "incomplete result")
        return data


def mismatch(expect, data):
    kind, expected = next(iter(expect.items()))
    if kind == "value":
        actual = data["value"]
    else:
        rows = data["rows"]
        require(
            isinstance(rows, list)
            and all(
                isinstance(row, list) and len(row) == len(data["columns"])
                for row in rows
            ),
            "invalid result",
        )
        if kind == "scalar":
            if len(rows) != 1 or len(rows[0]) != 1:
                return "expected one row and one column"
            actual = rows[0][0]
        else:
            actual = len(rows) if kind == "row_count" else rows
    # JSON comparison keeps booleans distinct from integers, including inside rows.
    if json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        return f"{kind} mismatch"
    return None


async def check(client, case):
    timeout = case.get("timeout_s", 0)
    deadline = time.monotonic() + timeout
    while True:
        remaining = deadline - time.monotonic()
        result = await asyncio.wait_for(
            client.read(case), min(25, remaining) if timeout else 25
        )
        failure = mismatch(case["expect"], result)
        if not failure or not timeout or deadline - time.monotonic() <= 0.5:
            return failure
        await asyncio.sleep(0.5)


async def run(cases, server):
    proc = await asyncio.create_subprocess_exec(
        server,
        stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL,
        limit=4 * 1024 * 1024,
    )
    client = Client(proc)
    failed = 0
    try:
        await asyncio.wait_for(client.initialize(), 10)
        for case in cases:
            try:
                failure = await check(client, case)
            except (
                OSError,
                ValueError,
                KeyError,
                IndexError,
                TypeError,
                AttributeError,
                asyncio.TimeoutError,
            ):
                # A timed-out read can leave a late response on this stream.
                print(f"ERROR {case['name']} (MCP error, timeout or incomplete result)")
                return 2
            if failure:
                failed += 1
                print(f"FAIL {case['name']} ({failure})")
            else:
                print(f"PASS {case['name']}")
        print(f"{len(cases) - failed}/{len(cases)} passed")
        return int(failed > 0)
    finally:
        proc.stdin.close()
        try:
            await asyncio.wait_for(proc.wait(), 2)
        except asyncio.TimeoutError:
            proc.kill()
            await proc.communicate()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path)
    parser.add_argument(
        "--server", default=os.getenv("RUSTGRID_MCP_BIN", "rustgrid-mcp")
    )
    args = parser.parse_args()
    try:
        cases = load_suite(args.suite)
    except (OSError, yaml.YAMLError, TypeError, ValueError, RecursionError) as exc:
        detail = (
            str(exc)
            if type(exc) is ValueError
            else "check YAML syntax, types and file path"
        )
        print(f"ERROR invalid suite ({detail})")
        return 2
    try:
        return asyncio.run(run(cases, args.server))
    except (OSError, ValueError, KeyError, TypeError, asyncio.TimeoutError):
        print("ERROR cannot start or initialize RustGrid MCP")
        return 2


if __name__ == "__main__":
    sys.exit(main())
