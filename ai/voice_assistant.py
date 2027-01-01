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
import importlib.util
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import wave
from typing import BinaryIO, Callable, Dict, Iterator, List, Optional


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

SAMPLE_RATE = 16000
VOICE_DEFAULTS: Dict[str, object] = {"engine": "auto", "language": "auto", "voice": "", "rate": 160, "pitch": 50, "piper_model": ""}
LANGUAGES = ("ar", "en", "fr", "id", "ur", "tr", "ms", "fa", "bn", "hi", "es", "de", "ru")


def check_voice_settings(changes: Dict[str, object]) -> Dict[str, object]:
    unknown = set(changes) - set(VOICE_DEFAULTS)
    if unknown:
        raise ValueError(f"unknown voice settings: {sorted(unknown)}")
    out = dict(changes)
    if out.get("engine", "auto") not in ("auto", "espeak-ng", "piper"):
        raise ValueError("engine must be auto, espeak-ng or piper")
    if out.get("language", "auto") not in ("auto",) + LANGUAGES:
        raise ValueError("unknown language")
    if out.get("voice") and not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9+_\-]{0,40}", str(out["voice"])):
        raise ValueError("invalid voice name")
    for key, low, high in (("rate", 80, 400), ("pitch", 0, 99)):
        if key in out:
            out[key] = int(out[key])
            if not low <= out[key] <= high:
                raise ValueError(f"{key} must be between {low} and {high}")
    if out.get("piper_model") and not (str(out["piper_model"]).endswith(".onnx") and os.path.isfile(str(out["piper_model"]))):
        raise ValueError("piper_model must be an existing .onnx file")
    return out


def guess_language(text: str) -> str:
    if re.search("[\u0679\u0688\u0691\u06ba\u06d2\u06be]", text):
        return "ur"
    return "ar" if re.search("[\u0600-\u06ff]", text) else "en"


def split_utterances(stream: BinaryIO, rate: int = SAMPLE_RATE, silence_dbfs: float = -40.0, pause: float = 0.8, longest: float = 15.0) -> Iterator[bytes]:
    """Cut raw 16-bit mono audio into stretches of sound separated by silence, as it arrives."""
    frame = int(rate * 0.03) * 2
    floor = 32768.0 * 10 ** (silence_dbfs / 20.0)
    kept: List[bytes] = []
    lead: List[bytes] = []
    loud = quiet = 0
    while True:
        chunk = stream.read(frame)
        ended = len(chunk) < frame
        if not ended:
            samples = struct.unpack(f"<{len(chunk) // 2}h", chunk)
            is_loud = math.sqrt(sum(x * x for x in samples) / len(samples)) > floor
            if is_loud:
                kept = kept or lead  # keep the soft start of the first word
                loud, quiet = loud + 1, 0
            elif kept:
                quiet += 1
            if kept:
                kept.append(chunk)
            else:
                lead = (lead + [chunk])[-10:]
        if kept and (ended or quiet * 0.03 >= pause or len(kept) * 0.03 >= longest):
            if loud >= 7:  # at least 0.2 s of sound, so a click is not an utterance
                yield b"".join(kept)
            kept, lead, loud, quiet = [], [], 0, 0
        if ended:
            return


class AminaVoiceAssistant:
    def __init__(self, require_wake_word: bool = True, engine: Optional[AminaLocalEngine] = None):
        self.engine = engine or AminaLocalEngine()
        self.require_wake_word = require_wake_word
        self.wake_words = ["amina", "أمينة", "يا أمينة", "امينه", "يا امينه"]
        self._model = None
        self.stt_backend = self._detect_stt_backend()
        self.tts_backend = self._detect_tts_backend()

    @staticmethod
    def _whisper_cpp() -> Optional[str]:
        model = os.environ.get("HALAL_WHISPER_CPP_MODEL", "")
        return shutil.which("whisper-cli") if os.path.isfile(model) else None

    @classmethod
    def _detect_stt_backend(cls) -> str:
        """Only backends that can really transcribe offline."""
        if cls._whisper_cpp():
            return "whisper.cpp"
        for mod in ("faster_whisper", "whisper"):
            if mod in sys.modules or importlib.util.find_spec(mod):
                return mod
        return "text-input-only"

    def _detect_tts_backend(self) -> str:
        wanted = self.settings()["engine"]
        if wanted in ("auto", "piper") and shutil.which("piper") and self._piper_model():
            return "piper"
        if wanted in ("auto", "espeak-ng") and shutil.which("espeak-ng"):
            return "espeak-ng"
        if sys.platform == "win32":
            return "sapi"
        return "text-output-only"

    # --- Voice settings --------------------------------------------------------------
    def settings(self) -> Dict[str, object]:
        with self.engine.store.connect() as db:
            row = db.execute("SELECT value FROM settings WHERE name='voice'").fetchone()
        return {**VOICE_DEFAULTS, **(json.loads(row["value"]) if row else {})}

    def configure(self, changes: Dict[str, object]) -> Dict[str, object]:
        merged = {**self.settings(), **check_voice_settings(changes)}
        with self.engine.store.connect() as db:
            db.execute("INSERT OR REPLACE INTO settings VALUES ('voice', ?)", (json.dumps(merged),))
        self.tts_backend = self._detect_tts_backend()
        return merged

    def _piper_model(self) -> str:
        path = str(self.settings()["piper_model"] or os.environ.get("PIPER_MODEL_PATH", ""))
        return path if os.path.isfile(path) else ""

    @staticmethod
    def voices() -> List[Dict[str, str]]:
        """Voices that the installed espeak-ng offers."""
        binary = shutil.which("espeak-ng")
        if not binary:
            return []
        done = subprocess.run([binary, "--voices"], capture_output=True, text=True, timeout=10, check=False)
        rows = [line.split() for line in done.stdout.splitlines()[1:]]
        return [{"id": r[1], "language": r[1].split("-")[0], "name": r[3].replace("_", " ")} for r in rows if len(r) >= 5]

    def contains_wake_word(self, text: str) -> bool:
        lower = (text or "").lower()
        norm = normalize_arabic(text or "")
        return any(w in lower or normalize_arabic(w) in norm for w in self.wake_words)

    def strip_wake_word(self, text: str) -> str:
        cleaned = text or ""
        for w in ("يا أمينة", "يا امينه", "أمينة", "امينه", "amina", "Amina"):
            cleaned = cleaned.replace(w, "")
        return cleaned.strip(" ,،:.")

    def transcribe_audio_file(self, audio_path: str, language: Optional[str] = None) -> str:
        """Transcribe a local audio file. Models must already be on this machine; nothing is downloaded."""
        if not os.path.isfile(audio_path):
            raise FileNotFoundError(f"Audio file not found: {audio_path}")
        if language is not None and language not in LANGUAGES:
            raise ValueError("unknown language")
        if self.stt_backend == "whisper.cpp":
            done = subprocess.run([str(self._whisper_cpp()), "-m", os.environ["HALAL_WHISPER_CPP_MODEL"], "-l", language or "auto", "-nt", "-np", "-f", os.path.abspath(audio_path)],
                                  capture_output=True, text=True, encoding="utf-8", timeout=300, check=False)
            if done.returncode != 0:
                raise RuntimeError(f"whisper.cpp failed: {done.stderr.strip()[-300:]}")
            return " ".join(done.stdout.split())
        size = os.environ.get("HALAL_WHISPER_MODEL", "tiny")
        if self.stt_backend == "faster_whisper":
            from faster_whisper import WhisperModel  # type: ignore

            if self._model is None:
                try:
                    self._model = WhisperModel(size, compute_type="int8", local_files_only=True)
                except Exception as e:
                    raise RuntimeError(f"the speech model '{size}' is not on this machine; set HALAL_WHISPER_MODEL to its folder") from e
            segments, _ = self._model.transcribe(audio_path, language=language)
            return " ".join(seg.text.strip() for seg in segments).strip()
        if self.stt_backend == "whisper":
            import whisper  # type: ignore

            cached = size if os.path.isfile(size) else os.path.join(os.path.expanduser("~"), ".cache", "whisper", f"{size}.pt")
            if not os.path.isfile(cached):
                raise RuntimeError(f"the speech model '{size}' is not on this machine; set HALAL_WHISPER_MODEL to its file")
            if self._model is None:
                self._model = whisper.load_model(cached)
            return str(self._model.transcribe(audio_path, language=language).get("text", "")).strip()
        raise RuntimeError(
            "No offline STT backend installed (whisper.cpp / faster_whisper / whisper). "
            "Pass --text '...' to query Amina directly."
        )

    # --- Listening -------------------------------------------------------------------
    def process_audio(self, pcm: bytes, rate: int = SAMPLE_RATE) -> Dict[str, object]:
        """One stretch of sound: transcribe it, look for the wake word, run the command."""
        with tempfile.TemporaryDirectory(prefix="amina-") as folder:
            path = os.path.join(folder, "utterance.wav")
            with wave.open(path, "wb") as wf:
                wf.setnchannels(1)
                wf.setsampwidth(2)
                wf.setframerate(rate)
                wf.writeframes(pcm)
            heard = self.transcribe_audio_file(path)
        return {"heard": heard, **self.process_utterance(heard)}

    def listen(self, stream: BinaryIO, on_result: Callable[[Dict[str, object]], None], rate: int = SAMPLE_RATE) -> int:
        """
        Run the wake word and commands over live 16-bit mono audio until it ends. Saying
        the wake word alone ("Amina") makes the next utterance a command.
        """
        handled, awake = 0, False
        for pcm in split_utterances(stream, rate):
            handled += 1
            required, self.require_wake_word = self.require_wake_word, self.require_wake_word and not awake
            try:
                result = self.process_audio(pcm, rate)
            finally:
                self.require_wake_word = required
            heard = str(result["heard"])
            awake = self.contains_wake_word(heard) and not self.strip_wake_word(heard)
            if awake:
                result = {"heard": heard, "triggered": True, "reason": "listening", "response": "نعم، أسمعك."}
            on_result(result)
        return handled

    def listen_microphone(self, on_result: Callable[[Dict[str, object]], None]) -> int:
        """Listen until interrupted, through arecord or parecord."""
        for name, args in (("arecord", ["-q", "-f", "S16_LE", "-r", str(SAMPLE_RATE), "-c", "1", "-t", "raw"]),
                           ("parecord", ["--raw", "--format=s16le", f"--rate={SAMPLE_RATE}", "--channels=1"])):
            binary = shutil.which(name)
            if binary:
                break
        else:
            raise RuntimeError("no recorder found; install alsa-utils or pulseaudio-utils")
        if self.stt_backend == "text-input-only":
            raise RuntimeError("no offline speech recognition is installed")
        recorder = subprocess.Popen([binary, *args], stdout=subprocess.PIPE)
        try:
            return self.listen(recorder.stdout, on_result)
        finally:
            recorder.terminate()
            recorder.wait(timeout=5)
            recorder.stdout.close()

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

    def synthesize(self, text: str) -> bytes:
        """Speech as WAV bytes, with the chosen voice, language, rate and pitch."""
        text = str(text or "").strip()
        if not 1 <= len(text) <= 5000:
            raise ValueError("text must have 1 to 5000 characters")
        cfg = self.settings()
        language = guess_language(text) if cfg["language"] == "auto" else str(cfg["language"])
        with tempfile.TemporaryDirectory(prefix="amina-") as folder:
            out = os.path.join(folder, "speech.wav")
            if self.tts_backend == "espeak-ng":
                command = [str(shutil.which("espeak-ng")), "-v", str(cfg["voice"] or language), "-s", str(cfg["rate"]), "-p", str(cfg["pitch"]), "-w", out, "--stdin"]
            elif self.tts_backend == "piper":
                command = [str(shutil.which("piper")), "--model", self._piper_model(), "--length_scale", f"{160 / int(cfg['rate']):.2f}", "--output_file", out]
            else:
                raise RuntimeError("no offline speech engine is installed (piper or espeak-ng)")
            done = subprocess.run(command, input=text.encode("utf-8"), capture_output=True, timeout=120, check=False)
            if done.returncode != 0 or not os.path.isfile(out) or os.path.getsize(out) <= 44:
                raise RuntimeError(f"{self.tts_backend} failed: {done.stderr.decode('utf-8', 'replace').strip()[-300:]}")
            with open(out, "rb") as f:
                return f.read()

    def speak(self, text: str) -> bool:
        """Say the text aloud. True only when a player reported success."""
        if not text:
            return False
        if self.tts_backend in ("espeak-ng", "piper"):
            player = next((p for p in ("pw-play", "paplay", "aplay") if shutil.which(p)), None)
            if player is None:
                safe_print(f"[TTS] No audio player (pw-play, paplay or aplay). {text}")
                return False
            try:
                audio = self.synthesize(text)
            except (RuntimeError, subprocess.TimeoutExpired) as e:
                safe_print(f"[TTS] {e}")
                return False
            with tempfile.TemporaryDirectory(prefix="amina-") as folder:
                path = os.path.join(folder, "speech.wav")
                with open(path, "wb") as f:
                    f.write(audio)
                return subprocess.run([str(shutil.which(player)), path], check=False, capture_output=True, timeout=600).returncode == 0
        if self.tts_backend == "sapi" and sys.platform == "win32":
            command = ("Add-Type -AssemblyName System.Speech; [Console]::InputEncoding = [Text.Encoding]::UTF8; "
                       "(New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())")
            return subprocess.run(["powershell", "-NoProfile", "-Command", command], input=text.encode("utf-8"), check=False).returncode == 0
        safe_print(f"[TTS fallback] {text}")
        return False


def main() -> None:
    parser = argparse.ArgumentParser(description="Halal OS Amina Voice Assistant")
    parser.add_argument("--text", help="Process a text utterance directly")
    parser.add_argument("--audio-file", help="Local audio file for offline Whisper transcription")
    parser.add_argument("--speak", action="store_true", help="Speak the reply via local TTS backend")
    parser.add_argument("--listen", action="store_true", help="Listen to the microphone for the wake word until Ctrl+C")
    parser.add_argument("--reminders", metavar="URL", help="Show and speak the prayer reminders of the service at URL, e.g. http://127.0.0.1:8088")
    parser.add_argument("--no-wake-word", action="store_true", help="Skip wake-word requirement")
    args = parser.parse_args()

    assistant = AminaVoiceAssistant(require_wake_word=not args.no_wake_word)
    safe_print(f"☪ Amina Voice Assistant (STT={assistant.stt_backend}, TTS={assistant.tts_backend})")

    if args.reminders:
        from reminders import watch

        watch(args.reminders, speak=assistant.speak)
        return
    if args.listen:
        def show(result: Dict[str, object]) -> None:
            if result.get("triggered"):
                safe_print(f"[Heard]: {result['heard']}\n[Reply]: {result['response']}")
                assistant.speak(str(result["response"]))

        try:
            assistant.listen_microphone(show)
        except KeyboardInterrupt:
            pass
        return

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
