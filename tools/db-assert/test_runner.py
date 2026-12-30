import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

import run
import stop


class RunnerTests(unittest.IsolatedAsyncioTestCase):
    def test_invalid_suites(self):
        valid = "- name: hello\n  connection_id: demo\n  sql: SELECT 1\n  expect: {scalar: 1}\n"
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "suite.yaml"
            for text in (
                "[]",
                valid * 2,
                valid + "  sql: SELECT 2",
                valid + "  key: x",
                valid + "  timeout_s: -1",
                valid.replace("scalar", "unknown"),
                valid.replace("scalar: 1", "row_count: true"),
            ):
                path.write_text(text)
                with self.subTest(text=text), self.assertRaises(ValueError):
                    run.load_suite(path)

    def test_exact_values(self):
        data = {"columns": ["n"], "rows": [[True]]}
        self.assertTrue(run.mismatch({"scalar": 1}, data))
        self.assertTrue(run.mismatch({"rows": [[1]]}, data))
        self.assertTrue(run.mismatch({"scalar": None}, {"rows": []}))
        self.assertIsNone(run.mismatch({"value": None}, {"value": None}))
        self.assertIsNone(run.mismatch({"row_count": 0}, {"rows": []}))

    async def test_incomplete_or_denied(self):
        client = run.Client(None)
        for reply in (
            {"isError": True},
            {"content": [{"text": json.dumps({"truncated": True})}]},
        ):
            client.rpc = AsyncMock(return_value=reply)
            with self.assertRaises(ValueError):
                await client.read({"sql": "SELECT 1", "connection_id": "demo"})

    async def test_poll(self):
        client = AsyncMock()
        client.read.side_effect = [{"value": None}, {"value": "ready"}]
        case = {"timeout_s": 2, "expect": {"value": "ready"}}
        self.assertIsNone(await run.check(client, case))
        self.assertEqual(client.read.await_count, 2)

    async def test_deadline(self):
        client = AsyncMock()
        client.read.side_effect = TimeoutError
        with self.assertRaises(TimeoutError):
            await run.check(client, {"timeout_s": 1})

    def test_hook(self):
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.object(stop, "ROOT", Path(folder)),
            patch.object(stop.subprocess, "run") as execute,
        ):
            self.assertEqual(stop.stop({}), {})
            execute.assert_not_called()
            (stop.ROOT / "db-assert.local.yaml").touch()
            execute.return_value.returncode = 1
            execute.return_value.stdout = "FAIL sample"
            self.assertEqual(stop.stop({})["decision"], "block")
            self.assertIn("systemMessage", stop.stop({"stop_hook_active": True}))
            execute.return_value.returncode = 0
            self.assertEqual(stop.stop({}), {})
