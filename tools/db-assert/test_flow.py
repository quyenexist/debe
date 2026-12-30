import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

import flow
import httpx


class FlowTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        output = patch("builtins.print")
        output.start()
        self.addCleanup(output.stop)
        self.variables = {"run_id": "abc123"}
        with patch.dict(os.environ, TEST_API_URL="http://localhost:8888"):
            self.spec, self.base = flow.prepare(
                flow.catalog()["checkout"], self.variables
            )

    async def execute(self, responses, code=0):
        self.calls = []

        def handle(request):
            self.calls.append(request.url.path)
            status, body = responses.pop(0)
            return httpx.Response(status, json=body)

        client = httpx.AsyncClient(transport=httpx.MockTransport(handle))
        self.verify = AsyncMock(return_value=code)
        with (
            patch.object(flow.httpx, "AsyncClient", return_value=client),
            patch.object(flow, "run", self.verify),
        ):
            return await flow.execute(self.spec, self.base, self.variables, "mcp")

    async def test_capture_assert_and_cleanup(self):
        responses = [(201, {"data": {"id": 7}}), (200, {"status": "paid"}), (204, None)]
        self.assertEqual(await self.execute(responses, 1), 1)
        self.assertEqual(
            self.calls, ["/orders", "/orders/7/pay", "/orders/by-reference/abc123"]
        )
        self.assertIn("'abc123'", self.verify.await_args.args[0][0]["sql"])

    async def test_failed_setup(self):
        self.assertEqual(await self.execute([(500, None), (404, None)]), 1)
        self.verify.assert_not_awaited()
        self.assertEqual(self.calls, ["/orders", "/orders/by-reference/abc123"])

    async def test_failed_business_result(self):
        responses = [
            (201, {"data": {"id": 7}}),
            (200, {"status": "pending"}),
            (204, None),
        ]
        self.assertEqual(await self.execute(responses), 1)
        self.verify.assert_not_awaited()
        self.assertEqual(self.calls[-1], "/orders/by-reference/abc123")

    async def test_cleanup_continues(self):
        self.spec["cleanup"] *= 2
        responses = [
            (201, {"data": {"id": 7}}),
            (200, {"status": "paid"}),
            (500, None),
            (204, None),
        ]
        self.assertEqual(await self.execute(responses), 1)
        self.assertEqual(len(self.calls), 4)

    async def test_mcp_exception(self):
        with (
            patch.object(flow, "run", side_effect=OSError),
            patch.object(flow, "request", AsyncMock()) as request,
        ):
            with self.assertRaises(OSError):
                await flow.execute(self.spec, self.base, self.variables, "missing")
            self.assertEqual(request.await_args.args[2]["method"], "DELETE")

    def test_templates(self):
        self.assertEqual(flow.render({"id": "${id}"}, {"id": 123}), {"id": 123})
        for value in (
            {"sql": "SELECT ${env.PATH}"},
            {"sql": "SELECT ${id}"},
            {"path": "/${id}"},
        ):
            with self.assertRaises(ValueError):
                flow.render(value, {"id": "../other"})
        with self.assertRaises(ValueError):
            flow.render("${missing}", {})

    def test_preflight(self):
        example = flow.catalog()["checkout"].read_text()
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.dict(os.environ, TEST_API_URL="http://localhost"),
        ):
            path = Path(folder) / "bad.yaml"
            for text in (
                "{}",
                example.replace("order_id}/pay", "missing}/pay"),
                example.replace("204, 404", "bad"),
                example.replace("rows:", "typo:"),
            ):
                path.write_text(text)
                with self.assertRaises(ValueError):
                    flow.prepare(path, self.variables)
