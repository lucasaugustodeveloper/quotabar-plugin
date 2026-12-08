#!/usr/bin/env python3
"""Safe T01 checks for the Codex app-server rate-limits response."""

import json
import shutil
import subprocess
import sys
import unittest


def describe_value(value):
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, (int, float)):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    if isinstance(value, dict):
        return "object"
    return "unknown"


def summarize_response(response):
    """Return field names and types only; never return response values."""
    if "error" in response:
        error = response["error"]
        return {"kind": "error", "code": error.get("code")}

    result = response.get("result")
    if not isinstance(result, dict):
        return {"kind": "invalid", "resultType": describe_value(result)}

    snapshot = result.get("rateLimits")
    if not isinstance(snapshot, dict):
        return {
            "kind": "success",
            "resultFields": sorted(result.keys()),
            "rateLimitsType": describe_value(snapshot),
        }

    windows = {}
    for name in ("primary", "secondary"):
        window = snapshot.get(name)
        windows[name] = (
            {key: describe_value(value) for key, value in sorted(window.items())}
            if isinstance(window, dict)
            else describe_value(window)
        )

    buckets = result.get("rateLimitsByLimitId")
    return {
        "kind": "success",
        "resultFields": sorted(result.keys()),
        "snapshotFields": sorted(snapshot.keys()),
        "windows": windows,
        "additionalBucketCount": len(buckets) if isinstance(buckets, dict) else None,
    }


def read_rate_limits():
    codex = shutil.which("codex")
    if not codex:
        raise RuntimeError("codex CLI is not installed")

    process = subprocess.Popen(
        [codex, "app-server", "--listen", "stdio://"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    requests = [
        {
            "id": 0,
            "method": "initialize",
            "params": {
                "clientInfo": {
                    "name": "quotabar-t01-smoke",
                    "title": "QuotaBar T01 smoke",
                    "version": "0.1.0",
                },
                "capabilities": {},
            },
        },
        {"method": "initialized"},
        {"id": 1, "method": "account/rateLimits/read", "params": {}},
    ]
    try:
        for request in requests:
            process.stdin.write(json.dumps(request) + "\n")
            process.stdin.flush()

        while True:
            line = process.stdout.readline()
            if not line:
                stderr = process.stderr.read()
                raise RuntimeError(
                    "app-server exited before the rate-limits reply "
                    f"(exit={process.wait()}, stderrBytes={len(stderr.encode())})"
                )
            try:
                message = json.loads(line)
            except json.JSONDecodeError:
                continue
            if message.get("id") == 1:
                return summarize_response(message)
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=5)


class SummaryTests(unittest.TestCase):
    def test_summary_keeps_schema_and_discards_account_values(self):
        response = {
            "id": 1,
            "result": {
                "accountId": "private-account-id",
                "rateLimits": {
                    "limitId": "private-limit-id",
                    "primary": {
                        "usedPercent": 42,
                        "windowDurationMins": 300,
                        "resetsAt": 1800000000,
                    },
                    "secondary": None,
                },
            },
        }
        summary = summarize_response(response)
        encoded = json.dumps(summary)

        self.assertEqual(summary["kind"], "success")
        self.assertEqual(summary["windows"]["primary"]["usedPercent"], "number")
        self.assertEqual(summary["windows"]["primary"]["resetsAt"], "number")
        self.assertNotIn("private-account-id", encoded)
        self.assertNotIn("private-limit-id", encoded)
        self.assertNotIn("42", encoded)

    def test_summary_reports_only_error_code(self):
        summary = summarize_response(
            {"id": 1, "error": {"code": -32001, "message": "private details"}}
        )

        self.assertEqual(summary, {"kind": "error", "code": -32001})


if __name__ == "__main__":
    if sys.argv[1:] == ["--live"]:
        print(json.dumps(read_rate_limits(), indent=2, sort_keys=True))
    else:
        unittest.main()
