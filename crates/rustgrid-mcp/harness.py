"""Exercise MCP with three disposable local databases and no RustGrid user profiles."""
import os
from pathlib import Path
import secrets
import subprocess
import time
from contextlib import ExitStack

ROOT = Path(__file__).resolve().parents[2]


def docker(*args, sql=None, check=True):
    return subprocess.run(
        ["docker", *args], input=sql, text=True, capture_output=True, check=check
    )


def start(stack, port, *args):
    instance = docker(
        "run", "-d", "--rm", "-p", f"127.0.0.1::{port}", *args
    ).stdout.strip()
    stack.callback(docker, "rm", "-f", instance, check=False)
    mapping = docker("port", instance, str(port)).stdout.strip()
    return instance, mapping.rsplit(":", 1)[1]


def ready(instance, *args):
    for _ in range(90):
        if docker("exec", instance, *args, check=False).returncode == 0:
            return
        time.sleep(1)
    raise RuntimeError("Timed out waiting for a database fixture")


def run(stack):
    password = secrets.token_hex(16)
    admin = secrets.token_hex(20)
    mysql, mysql_port = start(
        stack, 3306, "-e", "MYSQL_DATABASE=fixture",
        "-e", f"MYSQL_ROOT_PASSWORD={admin}", "mysql:8.4"
    )
    pg, pg_port = start(
        stack, 5432, "-e", "POSTGRES_DB=fixture",
        "-e", f"POSTGRES_PASSWORD={admin}", "postgres:16-alpine"
    )
    cache, cache_port = start(
        stack, 6379, "redis:7-alpine", "redis-server", "--requirepass", password
    )
    ready(mysql, "mysqladmin", "-h127.0.0.1", "ping")
    ready(pg, "pg_isready", "-h", "127.0.0.1", "-U", "postgres")
    ready(cache, "redis-cli", "ping")
    mysql_cli = ("-e", f"MYSQL_PWD={admin}", mysql, "mysql", "-uroot", "fixture")
    pg_cli = (pg, "psql", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-d", "fixture")
    redis_cli = ("-e", f"REDISCLI_AUTH={password}", cache, "redis-cli")
    docker("exec", "-i", *mysql_cli, sql=f"""
        CREATE TABLE sample(id INT PRIMARY KEY, doc JSON, label VARCHAR(32));
        INSERT INTO sample VALUES (1, JSON_OBJECT('ok', true), 'hello');
        CREATE USER 'reader'@'%' IDENTIFIED BY '{password}';
        GRANT SELECT ON fixture.* TO 'reader'@'%';
    """)
    docker("exec", "-i", *pg_cli, sql=f"""
        CREATE TABLE sample(id integer PRIMARY KEY, label text, doc jsonb);
        INSERT INTO sample VALUES(1,'hello','{{"ok":true}}');
        CREATE USER reader PASSWORD '{password}';
        GRANT SELECT ON sample TO reader;
    """)
    docker("exec", *redis_cli, "SET", "test:one", "test-value")
    env = dict(os.environ, RG_TEST_PORT=mysql_port, RG_TEST_PASSWORD=password,
               RG_PG_PORT=pg_port, RG_REDIS_PORT=cache_port)
    subprocess.run(
        ["cargo", "test", "--locked", "-p", "rustgrid-mcp", "--", "--include-ignored"],
        cwd=ROOT, env=env, check=True, timeout=1200
    )
    # Check database state outside the MCP server as an independent postcondition.
    query = "SELECT label FROM sample ORDER BY id"
    observed = [
        docker("exec", *mysql_cli, "-N", "-e", query).stdout.strip(),
        docker("exec", *pg_cli, "-Atc", query).stdout.strip(),
        docker("exec", *redis_cli, "GET", "test:one").stdout.strip(),
    ]
    if observed != ["hello", "hello", "test-value"]:
        raise RuntimeError("Unexpected fixture mutation")
    print("PASS: MCP tool tests passed and all three sample values are unchanged.")


if __name__ == "__main__":
    with ExitStack() as resources:
        run(resources)
