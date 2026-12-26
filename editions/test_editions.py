#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Unit tests for Halal OS Enterprise, Education, and Mosque Editions."""

import os
import unittest

from policy_engine import check_exam_url, check_rbac, evaluate_compliance, load_edition_policy

EDITIONS_DIR = os.path.dirname(os.path.abspath(__file__))


class TestHalalOSEditions(unittest.TestCase):
    def test_enterprise_compliance_pass_and_fail(self):
        pol = load_edition_policy("enterprise")
        good_device = {
            "luks_enabled": True,
            "secure_boot": True,
            "mfa_enabled": True,
            "pbkdf2_iterations": 100000,
            "telemetry_enabled": False,
            "audit_retention_days": 365,
            "unsigned_packages_allowed": False,
        }
        res_ok = evaluate_compliance(pol, good_device)
        self.assertTrue(res_ok["compliant"])
        self.assertEqual(res_ok["score_pct"], 100.0)

        bad_device = dict(good_device, mfa_enabled=False, telemetry_enabled=True, pbkdf2_iterations=1000)
        res_bad = evaluate_compliance(pol, bad_device)
        self.assertFalse(res_bad["compliant"])
        self.assertIn("mfa_enforced", res_bad["failed_checks"])
        self.assertIn("zero_telemetry", res_bad["failed_checks"])
        self.assertIn("pbkdf2_strength", res_bad["failed_checks"])

    def test_enterprise_rbac(self):
        pol = load_edition_policy("enterprise")
        self.assertTrue(check_rbac(pol, "admin", "fleet:manage"))
        self.assertFalse(check_rbac(pol, "guest", "fleet:manage"))
        self.assertTrue(check_rbac(pol, "auditor", "audit:read"))
        self.assertFalse(check_rbac(pol, "auditor", "policy:write"))

    def test_education_exam_lock(self):
        pol = load_edition_policy("education")
        self.assertTrue(check_exam_url(pol, "https://exam.school.halalos/quiz/1")["allowed"])
        self.assertTrue(check_exam_url(pol, "https://quran.com/1")["allowed"])
        self.assertFalse(check_exam_url(pol, "https://social-media.example/feed")["allowed"])
        self.assertFalse(check_exam_url(pol, "https://evil-exam.school.halalos.attacker.com")["allowed"])

    def test_mosque_kiosk_assets_present(self):
        self.assertTrue(os.path.isfile(os.path.join(EDITIONS_DIR, "mosque", "index.html")))
        self.assertTrue(os.path.isfile(os.path.join(EDITIONS_DIR, "mosque", "mosque.js")))


if __name__ == "__main__":
    unittest.main()
