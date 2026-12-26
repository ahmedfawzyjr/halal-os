#!/usr/bin/env python3
"""Unit tests for security/yara_scanner.py."""

import json
import os
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "yara_scanner.py")


class TestYaraScanner(unittest.TestCase):
    def test_clean_and_threat_json_output(self):
        with tempfile.TemporaryDirectory() as td:
            clean_file = os.path.join(td, "clean.txt")
            with open(clean_file, "w", encoding="utf-8") as f:
                f.write("Bismillah safe content")

            res_clean = subprocess.run([sys.executable, SCRIPT, clean_file, "--json"], capture_output=True, text=True)
            self.assertEqual(res_clean.returncode, 0)
            data_clean = json.loads(res_clean.stdout)
            self.assertTrue(data_clean["clean"])
            self.assertEqual(data_clean["total_threats"], 0)

            bad_file = os.path.join(td, "bad.txt")
            with open(bad_file, "w", encoding="utf-8") as f:
                f.write("uploading to google-analytics.com/ping/analytics")

            res_bad = subprocess.run([sys.executable, SCRIPT, bad_file, "--json"], capture_output=True, text=True)
            self.assertEqual(res_bad.returncode, 2)
            data_bad = json.loads(res_bad.stdout)
            self.assertFalse(data_bad["clean"])
            self.assertGreaterEqual(data_bad["total_threats"], 1)


if __name__ == "__main__":
    unittest.main()
