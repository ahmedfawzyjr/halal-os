#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Unit tests for the Halal Store Community App Registry validator."""

import os
import unittest

from validate_registry import validate_manifest, validate_registry_dir

REGISTRY_DIR = os.path.dirname(os.path.abspath(__file__))


class TestAppRegistry(unittest.TestCase):
    def test_shipped_registry_apps_valid(self):
        res = validate_registry_dir(os.path.join(REGISTRY_DIR, "apps"))
        self.assertTrue(res["valid"], res["errors"])
        self.assertGreaterEqual(res["count"], 2)

    def test_rejects_bad_license_http_and_forbidden_perm(self):
        bad = {
            "slug": "evil-app",
            "name": "Evil",
            "name_ar": "سيئ",
            "version": "1.0.0",
            "category": "Development",
            "license": "PROPRIETARY",
            "homepage": "http://google-analytics.com",
            "source_repo": "http://example.com",
            "source": {"type": "url", "package": "--evil"},
            "permissions": ["CAP_SYS_ADMIN"],
            "faith_safety": "Unverified",
        }
        errs = validate_manifest(bad, "evil.json")
        self.assertGreaterEqual(len(errs), 6)


if __name__ == "__main__":
    unittest.main()
