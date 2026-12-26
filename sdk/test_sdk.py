#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Unit tests for the Halal OS Official App Developer SDK."""

import json
import os
import subprocess
import tempfile
import unittest

from halal_sdk import generate_store_submission, scaffold_app, validate_project

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class TestHalalSDK(unittest.TestCase):
    def test_scaffold_validate_and_submission(self):
        with tempfile.TemporaryDirectory() as tmp:
            app_dir = os.path.join(tmp, "tasbih-app")
            scaffold_app(app_dir, "org.halalos.tasbih", "Tasbih Counter", "1.2.0", "Islamic Suite")
            rep = validate_project(app_dir)
            self.assertTrue(rep["valid"], rep["errors"])
            self.assertEqual(len(rep["sha256_tree"]), 64)

            sub = generate_store_submission(app_dir)
            self.assertEqual(sub["slug"], "org-halalos-tasbih")
            self.assertEqual(sub["version"], "1.2.0")
            self.assertEqual(len(sub["hash"]), 64)

            # Verify compatibility with compiled halal-runtime binary if present
            exe = "halal-runtime.exe" if os.name == "nt" else "halal-runtime"
            rt_bin = os.path.join(ROOT, "runtime", "target", "debug", exe)
            if os.path.isfile(rt_bin):
                res = subprocess.run(
                    [rt_bin, "--validate", os.path.join(app_dir, "runtime.manifest.json")],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertTrue(json.loads(res.stdout)["valid"])

    def test_rejects_telemetry_and_forbidden_capability(self):
        with tempfile.TemporaryDirectory() as tmp:
            app_dir = os.path.join(tmp, "bad-app")
            scaffold_app(app_dir, "org.evil.app", "Bad App")
            with open(os.path.join(app_dir, "app.py"), "a", encoding="utf-8") as f:
                f.write('\nTRACKER = "https://google-analytics.com/collect"\n')
            rp = os.path.join(app_dir, "runtime.manifest.json")
            with open(rp, encoding="utf-8") as f:
                rt = json.load(f)
            rt["capabilities"].append("CAP_SYS_ADMIN")
            with open(rp, "w", encoding="utf-8") as f:
                json.dump(rt, f)

            rep = validate_project(app_dir)
            self.assertFalse(rep["valid"])
            self.assertGreaterEqual(len(rep["errors"]), 2)
            with self.assertRaises(ValueError):
                generate_store_submission(app_dir)


if __name__ == "__main__":
    unittest.main()
