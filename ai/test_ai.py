#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Unit & live HTTP server tests for Amina AI Engine and Voice Assistant."""

import json
import os
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from local_engine import AminaLocalEngine, create_server, moderate_content
from voice_assistant import AminaVoiceAssistant


def _http_get_json(url: str):
    with urllib.request.urlopen(url, timeout=5) as resp:
        return resp.status, json.loads(resp.read().decode("utf-8"))


def _http_post_json(url: str, payload: dict):
    data = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"}, method="POST")
    with urllib.request.urlopen(req, timeout=5) as resp:
        return resp.status, json.loads(resp.read().decode("utf-8"))


class TestAminaLocalEngine(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.db_path = os.path.join(self.tmpdir.name, "amina_test.db")
        self.engine = AminaLocalEngine(db_path=self.db_path)

    def tearDown(self):
        self.tmpdir.cleanup()

    def test_prayer_and_qibla_real_calculations(self):
        prayer_res = self.engine.execute_command("مواقيت الصلاة في القاهرة")
        self.assertEqual(prayer_res["action"], "SHOW_PRAYER_TIMES")
        self.assertIn("Fajr", prayer_res["data"]["prayers"])
        self.assertIn("next_prayer", prayer_res["data"])

        qibla_res = self.engine.execute_command("اتجاه القبلة في لندن")
        self.assertEqual(qibla_res["action"], "OPEN_QIBLA_COMPASS")
        self.assertAlmostEqual(qibla_res["data"]["qibla_bearing_deg"], 119.0, delta=2.0)

    def test_zakat_numeric_calculation(self):
        res = self.engine.execute_command("احسب زكاة مبلغ 10000")
        self.assertEqual(res["action"], "OPEN_ZAKAT_CALCULATOR")
        self.assertTrue(res["data"]["is_eligible"])
        self.assertEqual(res["data"]["zakat_due"], 250.0)

    def test_khushu_toggle(self):
        on_res = self.engine.execute_command("تفعيل وضع الخشوع")
        self.assertEqual(on_res["action"], "ENABLE_KHUSHU_MODE")
        self.assertTrue(self.engine.system_status["khushu_mode"])

        off_res = self.engine.execute_command("إيقاف وضع الخشوع")
        self.assertEqual(off_res["action"], "DISABLE_KHUSHU_MODE")
        self.assertFalse(self.engine.system_status["khushu_mode"])

    def test_fts5_rag_and_quran_lookup(self):
        rag_res = self.engine.execute_command("الاعمال بالنيات")
        self.assertEqual(rag_res["action"], "RAG_KNOWLEDGE_RETRIEVAL")
        self.assertIn("البخاري", rag_res["source"])

        quran_res = self.engine.execute_command("اقرأ سورة الإخلاص")
        self.assertEqual(quran_res["action"], "RECITATION_START")
        self.assertEqual(quran_res["surah_id"], 112)

    def test_content_moderation(self):
        safe = moderate_content("Learn Python and read Surah Al-Fatiha")
        self.assertTrue(safe["allowed"])
        self.assertEqual(safe["verdict"], "SAFE_HALAL")

        flagged = moderate_content("Visit online casino poker and google-analytics.com")
        self.assertFalse(flagged["allowed"])
        self.assertEqual(flagged["verdict"], "FLAGGED")
        self.assertGreaterEqual(len(flagged["flags"]), 2)

    def test_voice_assistant_enforces_wake_word(self):
        va = AminaVoiceAssistant(require_wake_word=True, engine=self.engine)
        missed = va.process_utterance("ما مواقيت الصلاة اليوم؟")
        self.assertFalse(missed["triggered"])
        self.assertEqual(missed["reason"], "wake_word_missing")

        hit = va.process_utterance("يا أمينة ما مواقيت الصلاة في القاهرة؟")
        self.assertTrue(hit["triggered"])
        self.assertEqual(hit["action"], "SHOW_PRAYER_TIMES")


class TestAminaHTTPServer(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory()
        self.db_path = os.path.join(self.tmpdir.name, "amina_http.db")
        self.server = create_server(host="127.0.0.1", port=0, db_path=self.db_path)
        self.port = self.server.server_address[1]
        self.base = f"http://127.0.0.1:{self.port}"
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=2)
        self.tmpdir.cleanup()

    def test_all_endpoints_live(self):
        code, health = _http_get_json(f"{self.base}/health")
        self.assertEqual(code, 200)
        self.assertEqual(health["status"], "healthy")

        code, prayer_winter = _http_get_json(f"{self.base}/api/v1/prayer?city=cairo&date=2026-12-26")
        self.assertEqual(code, 200)
        code, prayer_summer = _http_get_json(f"{self.base}/api/v1/prayer?city=cairo&date=2026-06-21")
        self.assertEqual(code, 200)
        self.assertNotEqual(prayer_winter["prayers"]["Fajr"], prayer_summer["prayers"]["Fajr"])

        code, qibla = _http_get_json(f"{self.base}/api/v1/qibla?city=new_york")
        self.assertEqual(code, 200)
        self.assertAlmostEqual(qibla["qibla_bearing_deg"], 58.5, delta=1.5)

        code, hijri = _http_get_json(f"{self.base}/api/v1/hijri?date=2026-12-26")
        self.assertEqual(code, 200)
        self.assertIn("hijri", hijri)
        self.assertEqual(len(hijri["events"]), 7)

        code, qres = _http_get_json(f"{self.base}/api/v1/quran/search?q=Fatiha")
        self.assertEqual(code, 200)
        self.assertGreater(qres["count"], 0)

        code, hres = _http_get_json(f"{self.base}/api/v1/hadith/search?q=intention")
        self.assertEqual(code, 200)
        self.assertGreater(hres["count"], 0)

        code, zakat = _http_post_json(f"{self.base}/api/v1/zakat", {"cash": 10000, "standard": "gold"})
        self.assertEqual(code, 200)
        self.assertEqual(zakat["zakat_due"], 250.0)

        code, mod = _http_post_json(f"{self.base}/api/v1/moderate", {"text": "casino betting"})
        self.assertEqual(code, 200)
        self.assertFalse(mod["allowed"])

        code, chat = _http_post_json(f"{self.base}/api/v1/chat", {"prompt": "تفعيل وضع الخشوع"})
        self.assertEqual(code, 200)
        self.assertEqual(chat["action"], "ENABLE_KHUSHU_MODE")

        # Wave 2 endpoints: summarize, translate, mosques, qada, prayer/ics, quran/juz
        code, summ = _http_post_json(f"{self.base}/api/v1/summarize", {
            "text": "Halal OS focuses on privacy. Privacy protects every user. Telemetry is blocked by default. Users control encryption keys. Local AI runs offline.",
            "max_sentences": 2,
        })
        self.assertEqual(code, 200)
        self.assertEqual(summ["selected_count"], 2)

        code, tr = _http_post_json(f"{self.base}/api/v1/translate", {"text": "privacy security prayer", "target_lang": "ar"})
        self.assertEqual(code, 200)
        self.assertGreaterEqual(tr["matched_terms"], 3)

        code, mosques = _http_get_json(f"{self.base}/api/v1/mosques?lat=30.0444&lon=31.2357&limit=2")
        self.assertEqual(code, 200)
        self.assertEqual(len(mosques["mosques"]), 2)

        code, qada_res = _http_post_json(f"{self.base}/api/v1/qada", {"prayer": "Dhuhr", "count": 2, "op": "missed"})
        self.assertEqual(code, 200)
        self.assertEqual(qada_res["summary"]["Dhuhr"], 2)

        code, juz = _http_get_json(f"{self.base}/api/v1/quran/juz")
        self.assertEqual(code, 200)
        self.assertEqual(juz["count"], 30)

        with urllib.request.urlopen(f"{self.base}/api/v1/prayer/ics?city=cairo&days=2", timeout=5) as resp:
            ics_text = resp.read().decode("utf-8")
            self.assertEqual(resp.status, 200)
            self.assertIn("BEGIN:VCALENDAR", ics_text)

        # Wave 3 endpoints: code/assist, email/reply, document/analyze, fatwa/guidance, models, quantize, federated, image/analyze
        code, ca = _http_post_json(f"{self.base}/api/v1/code/assist", {
            "code": "password = 'SuperSecret123'\nurl = 'http://evil.example'\neval(x)",
            "language": "python",
        })
        self.assertEqual(code, 200)
        self.assertGreaterEqual(ca["issue_count"], 3)
        self.assertLess(ca["security_score"], 50)

        code, em_en = _http_post_json(f"{self.base}/api/v1/email/reply", {"subject": "Project Meeting", "body": "Can we meet tomorrow?", "tone": "formal", "lang": "en"})
        self.assertEqual(code, 200)
        self.assertEqual(em_en["language"], "en")
        self.assertEqual(len(em_en["suggestions"]), 3)

        code, em_ar = _http_post_json(f"{self.base}/api/v1/email/reply", {"subject": "اجتماع العمل", "body": "السلام عليكم", "tone": "formal", "lang": "ar"})
        self.assertEqual(code, 200)
        self.assertEqual(em_ar["language"], "ar")
        self.assertEqual(len(em_ar["suggestions"]), 3)

        code, doc = _http_post_json(f"{self.base}/api/v1/document/analyze", {
            "text": "Privacy is essential in Halal OS. Encryption protects user privacy and offline AI preserves sovereignty."
        })
        self.assertEqual(code, 200)
        self.assertEqual(doc["language"], "en")
        self.assertGreaterEqual(doc["word_count"], 12)
        self.assertIn("privacy", doc["top_keywords"])
        self.assertTrue(doc["moderation"]["allowed"])

        code, fq = _http_post_json(f"{self.base}/api/v1/fatwa/guidance", {"topic": "travel prayer qasr"})
        self.assertEqual(code, 200)
        self.assertTrue(fq["matched"])
        self.assertIn("NOT a binding Fatwa", fq["disclaimer"])

        code, fq2 = _http_post_json(f"{self.base}/api/v1/fatwa/guidance", {"topic": "riba bank loan"})
        self.assertEqual(code, 200)
        self.assertTrue(fq2["matched"])

        code, models = _http_get_json(f"{self.base}/api/v1/models")
        self.assertEqual(code, 200)
        self.assertGreaterEqual(models["count"], 6)

        code, quant = _http_post_json(f"{self.base}/api/v1/models/quantize", {"params_billions": 7.0, "quant": "Q4_K_M", "context_length": 4096})
        self.assertEqual(code, 200)
        self.assertGreater(quant["estimated_ram_gb"], 0)
        self.assertGreater(quant["compression_ratio"], 3.0)

        code, fed = _http_get_json(f"{self.base}/api/v1/federated/demo")
        self.assertEqual(code, 200)
        self.assertTrue(fed["improved"])
        self.assertFalse(fed["raw_data_shared"])
        self.assertLess(fed["final_mse"], fed["initial_mse"] * 0.2)

    def test_federated_learning_module(self):
        from federated import clip_update, run_federated_demo

        clipped = clip_update([3.0, 4.0], max_norm=1.0)
        self.assertAlmostEqual((clipped[0] ** 2 + clipped[1] ** 2) ** 0.5, 1.0, places=5)
        res = run_federated_demo(num_clients=4, rounds=20)
        self.assertTrue(res["improved"])
        self.assertFalse(res["raw_data_shared"])
        self.assertLess(res["final_mse"], res["initial_mse"] * 0.2)

    def test_image_guard_and_endpoint(self):
        from image_guard import HAS_PIL, inspect_image, strip_exif_metadata

        if HAS_PIL:
            from PIL import Image

            src = os.path.join(self.tmpdir.name, "with_exif.jpg")
            dst = os.path.join(self.tmpdir.name, "clean.jpg")
            img = Image.new("RGB", (32, 32), color=(40, 120, 80))
            exif = img.getexif()
            exif[271] = "HalalTestCam"
            img.save(src, format="JPEG", exif=exif.tobytes())

            before = inspect_image(src)
            self.assertTrue(before["has_exif"])
            self.assertEqual(len(before["dhash"]), 16)

            code, api_res = _http_post_json(f"{self.base}/api/v1/image/analyze", {"path": src})
            self.assertEqual(code, 200)
            self.assertTrue(api_res["has_exif"])

            stripped = strip_exif_metadata(src, dst)
            self.assertTrue(stripped["stripped"])
            self.assertFalse(inspect_image(dst)["has_exif"])
        else:
            # Minimal valid 1x1 PNG fallback test
            import base64
            png_bytes = base64.b64decode(
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
            )
            src = os.path.join(self.tmpdir.name, "tiny.png")
            with open(src, "wb") as f:
                f.write(png_bytes)
            info = inspect_image(src)
            self.assertEqual(info["format"], "PNG")
            self.assertEqual(len(info["dhash"]), 16)

    def test_voice_assistant_wav_vad(self):
        import struct
        import wave
        from voice_assistant import analyze_wav

        wav_path = os.path.join(self.tmpdir.name, "tone.wav")
        with wave.open(wav_path, "wb") as wf:
            wf.setnchannels(1)
            wf.setsampwidth(2)
            wf.setframerate(8000)
            samples = [int(12000 * ((i % 20) / 10 - 1)) for i in range(800)]
            wf.writeframes(struct.pack(f"<{len(samples)}h", *samples))
        info = analyze_wav(wav_path)
        self.assertTrue(info["speech_detected"])
        self.assertAlmostEqual(info["duration_sec"], 0.1, delta=0.01)


if __name__ == "__main__":
    unittest.main()
