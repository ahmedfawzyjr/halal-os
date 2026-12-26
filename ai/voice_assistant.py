#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
☪ Halal OS - Amina AI Voice Assistant Engine v2.0
Connected directly to AminaLocalEngine for real offline NLU, astronomical
prayer calculations, Quran/Hadith search, and Zakat computation.
Supports optional local STT (faster-whisper / whisper) and local TTS
(piper / espeak-ng / Windows SAPI) backends with honest availability reporting.
"""

import argparse
import math
import os
import shutil
import struct
import subprocess
import sys
import wave
from typing import Dict, Optional


def analyze_wav(audio_path: str, silence_dbfs: float = -40.0) -> Dict[str, object]:
    """Pure-stdlib WAV analyzer computing duration, sample rate, RMS dBFS, and VAD flag."""
    with wave.open(audio_path, "rb") as wf:
        channels = wf.getnchannels()
        sampwidth = wf.getsampwidth()
        framerate = wf.getframerate()
        nframes = wf.getnframes()
        raw = wf.readframes(nframes)
    duration = nframes / float(framerate or 1)
    if sampwidth == 2 and raw:
        samples = struct.unpack(f"<{len(raw) // 2}h", raw)
        mean_sq = sum(s * s for s in samples) / max(1, len(samples))
        rms = math.sqrt(mean_sq) / 32768.0
    else:
        rms = 0.0
    dbfs = 20.0 * math.log10(max(rms, 1e-9))
    return {
        "channels": channels,
        "sample_rate": framerate,
        "duration_sec": round(duration, 3),
        "rms_dbfs": round(dbfs, 2),
        "speech_detected": dbfs > silence_dbfs,
    }

if hasattr(sys.stdout, "reconfigure"):
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from local_engine import AminaLocalEngine, normalize_arabic, safe_print  # noqa: E402


class AminaVoiceAssistant:
    def __init__(self, require_wake_word: bool = True, engine: Optional[AminaLocalEngine] = None):
        self.engine = engine or AminaLocalEngine()
        self.require_wake_word = require_wake_word
        self.wake_words = ["amina", "أمينة", "يا أمينة", "امينه", "يا امينه"]
        self.stt_backend = self._detect_stt_backend()
        self.tts_backend = self._detect_tts_backend()

    @staticmethod
    def _detect_stt_backend() -> str:
        for mod in ("faster_whisper", "whisper", "speech_recognition"):
            try:
                __import__(mod)
                return mod
            except ImportError:
                continue
        return "text-input-only"

    @staticmethod
    def _detect_tts_backend() -> str:
        if shutil.which("piper"):
            return "piper"
        if shutil.which("espeak-ng"):
            return "espeak-ng"
        if sys.platform == "win32":
            return "sapi"
        return "text-output-only"

    def contains_wake_word(self, text: str) -> bool:
        lower = (text or "").lower()
        norm = normalize_arabic(text or "")
        return any(w in lower or normalize_arabic(w) in norm for w in self.wake_words)

    def strip_wake_word(self, text: str) -> str:
        cleaned = text or ""
        for w in ("يا أمينة", "يا امينه", "أمينة", "امينه", "amina", "Amina"):
            cleaned = cleaned.replace(w, "")
        return cleaned.strip(" ,،:.")

    def transcribe_audio_file(self, audio_path: str) -> str:
        """Transcribe a local audio file using installed offline STT backend."""
        if not os.path.isfile(audio_path):
            raise FileNotFoundError(f"Audio file not found: {audio_path}")
        if self.stt_backend == "faster_whisper":
            from faster_whisper import WhisperModel  # type: ignore

            model = WhisperModel("tiny", compute_type="int8")
            segments, _ = model.transcribe(audio_path)
            return " ".join(seg.text.strip() for seg in segments).strip()
        if self.stt_backend == "whisper":
            import whisper  # type: ignore

            model = whisper.load_model("tiny")
            result = model.transcribe(audio_path)
            return str(result.get("text", "")).strip()
        raise RuntimeError(
            "No offline STT backend installed (faster_whisper / whisper). "
            "Pass --text '...' to query Amina directly."
        )

    def process_utterance(self, utterance: str) -> Dict[str, object]:
        """Strictly enforce wake-word detection (unless disabled) and route to AminaLocalEngine."""
        text = (utterance or "").strip()
        if not text:
            return {"triggered": False, "reason": "empty_input", "response": ""}

        if self.require_wake_word and not self.contains_wake_word(text):
            return {
                "triggered": False,
                "reason": "wake_word_missing",
                "response": "لم يتم التعرف على كلمة التنبيه (يا أمينة / Amina).",
            }

        command_text = self.strip_wake_word(text) if self.require_wake_word else text
        result = self.engine.execute_command(command_text or text)
        return {
            "triggered": True,
            "query": command_text or text,
            "action": result.get("action"),
            "response": result.get("response"),
            "data": result.get("data"),
        }

    def speak(self, text: str) -> bool:
        """Synthesize speech using the available local TTS backend."""
        if not text:
            return False
        if self.tts_backend == "espeak-ng":
            proc = subprocess.run(["espeak-ng", text], check=False)
            return proc.returncode == 0
        if self.tts_backend == "piper":
            model_path = os.environ.get("PIPER_MODEL_PATH", "")
            if not model_path or not os.path.isfile(model_path):
                safe_print("[TTS] Piper installed but PIPER_MODEL_PATH is not set; printing text only.")
                return False
            proc = subprocess.run(
                ["piper", "--model", model_path, "--output_file", os.devnull],
                input=text.encode("utf-8"),
                check=False,
            )
            return proc.returncode == 0
        if self.tts_backend == "sapi" and sys.platform == "win32":
            escaped = text.replace("'", "''")
            cmd = (
                "Add-Type -AssemblyName System.Speech; "
                "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
                f"$s.Speak('{escaped}')"
            )
            proc = subprocess.run(["powershell", "-NoProfile", "-Command", cmd], check=False)
            return proc.returncode == 0
        safe_print(f"[TTS fallback] {text}")
        return False


def main() -> None:
    parser = argparse.ArgumentParser(description="Halal OS Amina Voice Assistant")
    parser.add_argument("--text", help="Process a text utterance directly")
    parser.add_argument("--audio-file", help="Local audio file for offline Whisper transcription")
    parser.add_argument("--speak", action="store_true", help="Speak the reply via local TTS backend")
    parser.add_argument("--no-wake-word", action="store_true", help="Skip wake-word requirement")
    args = parser.parse_args()

    assistant = AminaVoiceAssistant(require_wake_word=not args.no_wake_word)
    safe_print(f"☪ Amina Voice Assistant (STT={assistant.stt_backend}, TTS={assistant.tts_backend})")

    if args.audio_file:
        text = assistant.transcribe_audio_file(args.audio_file)
    elif args.text:
        text = args.text
    else:
        text = "يا أمينة، ما مواقيت الصلاة في القاهرة؟"

    result = assistant.process_utterance(text)
    safe_print(f"[Triggered]: {result.get('triggered')} | [Action]: {result.get('action', result.get('reason'))}")
    safe_print(f"[Reply]: {result.get('response')}")
    if args.speak and result.get("response"):
        assistant.speak(str(result["response"]))


if __name__ == "__main__":
    main()
