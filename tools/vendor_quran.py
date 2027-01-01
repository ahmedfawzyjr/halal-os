#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Vendor the offline Quran, tafsir, tajweed and hadith data under islamic/data/.

Every download is pinned (npm version + sha512 integrity, or Git commit +
sha256) and refused when it differs. No verse is typed, repaired or generated
here: the Arabic text is copied code point for code point from the package and
then compared, letter by letter, with a second independent edition.

  python3 tools/vendor_quran.py                 download, verify and write
  python3 tools/vendor_quran.py --check         verify the files already in the repo (offline)
  python3 tools/vendor_quran.py --morphology D  fetch the GPL word-by-word morphology into
                                                directory D (never written into this MIT repo)

Sources (licences in islamic/data/NOTICE.md):
  @quran.ws/text 1.0.0         Arabic Uthmani text of the King Fahd Complex (Hafs), plain spelling,
                               pages, juz, hizb, sajdas
  quran-json 3.1.2             second Arabic edition, used only for the comparison
  qurany-js (pinned below)     translations (QuranEnc.com editions and public-domain works)
  @quran.ws/tajweed-*  0.6.0   tajweed annotations and rule names
  spa5k/tafsir_api             Tafsir al-Jalalayn (Arabic, 15th century)
  fawazahmed0/hadith-api       Arabic text of Sahih al-Bukhari and Sahih Muslim
"""

import argparse
import base64
import difflib
import gzip
import hashlib
import io
import json
import os
import re
import sys
import tarfile
import urllib.request
import zlib
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ISLAMIC = os.path.join(ROOT, "islamic")
DATA = os.path.join(ISLAMIC, "data")

NPM = {
    "quran-json": ("3.1.2", "https://registry.npmjs.org/quran-json/-/quran-json-3.1.2.tgz",
                   "sha512-K0RURQSueVUMpDkZCnfXhck6YCX2lEJCar0SsI2naNDgei/crtrVfRHavZk14tw0TJlGQd/zl3tABSOGQrJLYQ=="),
    "@quran.ws/text": ("1.0.0", "https://registry.npmjs.org/@quran.ws/text/-/text-1.0.0.tgz",
                       "sha512-A1lkSSH/0mABnXX23w2m+HP0dikm2cq51W7bgBJ990xaA5LaldZav9WuM8GR2p6Q1dZCc9VhD28EyM8+0FS1qQ=="),
    "qurany-js": ("0.0.7", "https://registry.npmjs.org/qurany-js/-/qurany-js-0.0.7.tgz", "sha512-y7Kxtjw1o/RBcT31CKWoaYc7jJGbSkWEsL/cYt0v/JFlFKG0uXXyxutQX1wcBpgHDPEk+utfAdCgnMofKlstcg=="),
    "@quran.ws/tajweed-annotations": ("0.6.0", "https://registry.npmjs.org/@quran.ws/tajweed-annotations/-/tajweed-annotations-0.6.0.tgz", "sha512-foR8W3m9Q3Bat/4FdVGBMBtcH89vjjQb6/dj4WIa9WrjqXVC99zki3/9j2dmADxkS5/HN8CdLuC2K/uoJdWGiQ=="),
    "@quran.ws/tajweed-rules": ("0.6.0", "https://registry.npmjs.org/@quran.ws/tajweed-rules/-/tajweed-rules-0.6.0.tgz", "sha512-WFt9doV7syRHRk09KxjZ3c2nRScn/QrlxzCckGXA8c8B7B/VsMvgKmJMCglXrg28uG4kVVWH+68KB9RM2qC5rg=="),
}
RAW = "https://raw.githubusercontent.com/"
TAFSIR_COMMIT = "3dc9adbd08e899343a55ae1883fb32dc6fa2e480"
TAFSIR_SHA256 = "3e50c50860cd1624d74eb9a9c6d3478a27618f5d61426811582106540deec182"  # sha256 over the 114 files in order
TAJWEED_EDITION = (RAW + "quran-ws/quran-tajweed/839ffe0e3ddb7a86f5609b4fda5f7a7dbfb95885/editions/uthmani-hafs.json",
                   "10b8aaefbbfe743f9886b3c46c88ab34f11de37de49bc7ca94d0cd1a87bdf84e")
HADITH_COMMIT = "df57907be35291c91ad6a6691180e22ca9920784"
HADITH = {
    "bukhari": ("ara-bukhari", "f887d8724f75fb6e1d5d29342a173af5346ad9b933173c85e6e3cb570063ea33",
                "Sahih al-Bukhari", "صحيح البخاري", "Muhammad ibn Ismail al-Bukhari (d. 256 AH / 870 CE)"),
    "muslim": ("ara-muslim", "2cb296f3455ff8a3da9f6a0ca3de75da675788b2fb446ad316df297838e48217",
               "Sahih Muslim", "صحيح مسلم", "Muslim ibn al-Hajjaj (d. 261 AH / 875 CE)"),
}
MORPHOLOGY = (RAW + "mustafa0x/quran-morphology/8f38b39016824284f9ed16ae15069ff9102c4acf/quran-morphology.txt",
              "742bfac59941b2cb09736d5b7aae694af50792261fb8450cbf6afafcc340645f")

TRANSLATIONS = {  # language -> (id in the package, licence, terms)
    "en": ("en-saheeh", "QuranEnc.com republication terms"),
    "fr": ("fr-hameedullah", "QuranEnc.com republication terms"),
    "id": ("id-affairs", "QuranEnc.com republication terms"),
    "ur": ("ur-kanzuliman", "Public domain (Ahmed Raza Khan, d. 1921; published 1911)"),
}

# The KFGQPC release writes the three "open" tanwin forms with the code points
# added in Unicode 6.1/7; quran-json uses the older encoding of the same signs.
TANWIN = {"\u08f0": "\u0657", "\u08f1": "\u065e", "\u08f2": "\u0656"}
# Signs that are not letters or vowels: pause marks, rub el hizb, sajda, its
# overline, the typographic tatweel. One edition keeps them outside the text.
NOT_TEXT = re.compile("[\u0640\u06d6-\u06db\u06de\u06e4\u06e9]")


def log(msg):
    print(msg, file=sys.stderr)


def fetch(url):
    if not url.startswith("https://"):
        raise ValueError("only https sources are allowed")
    with urllib.request.urlopen(url, timeout=120) as resp:
        return resp.read()


def fetch_sha256(url, expected):
    data = fetch(url)
    got = hashlib.sha256(data).hexdigest()
    if got != expected:
        raise SystemExit(f"integrity failure for {url}: {got}")
    return data


def npm_files(name, wanted):
    version, url, integrity = NPM[name]
    data = fetch(url)
    got = "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
    if got != integrity:
        raise SystemExit(f"integrity failure for {name}@{version}")
    log(f"ok {name}@{version} ({len(data)} bytes, integrity verified)")
    out = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        for member in wanted:  # read named members in memory, nothing is extracted to disk
            out[member] = tar.extractfile("package/" + member).read()
    return out


def older_tanwin(text):
    for new, old in TANWIN.items():
        text = text.replace(new, old)
    return text


def comparable(text):
    text = older_tanwin(text)
    text = NOT_TEXT.sub("", text.replace("\u2009", " "))
    return re.sub(r"\s+", " ", text).strip()


def letters(text):
    """Consonant skeleton: no vowels or signs. A hamza is dropped with its seat kept,
    because the editions encode it as a letter, a composed letter or a combining sign."""
    for seats, base in (("أإآٱ", "ا"), ("ؤ", "و"), ("ئى", "ي")):
        text = re.sub(f"[{seats}]", base, text)
    return re.sub("[^\u0627-\u063a\u0641-\u064a]", "", text)


def load_repo_metadata():
    sys.path.insert(0, ISLAMIC)
    from quran_hadith import QURAN_SURAHS
    from services import QURAN_AJZAA
    return QURAN_SURAHS, QURAN_AJZAA


def dump(path, obj, pretty=False):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":"), indent=1 if pretty else None).encode("utf-8") + b"\n"
    if path.endswith(".gz"):
        raw = gzip.compress(raw, 9, mtime=0)
    with open(path, "wb") as f:
        f.write(raw)


def read(path):
    with open(path, "rb") as f:
        raw = f.read()
    return json.loads(gzip.decompress(raw) if path.endswith(".gz") else raw)


def split(flat, counts):
    out, i = [], 0
    for n in counts:
        out.append(flat[i:i + n])
        i += n
    assert i == len(flat)
    return out


def remap_tajweed(spans, edition, keys, flat):
    """Move span offsets from the annotated edition onto our text; drop what does not map."""
    out, moved, dropped = {}, 0, 0
    for key, text in zip(keys, flat):
        src = older_tanwin(edition[key])
        text = older_tanwin(text)
        mine = spans.get(key, [])
        if src == text:
            pos = None
        else:
            pos = {}
            for tag, a0, a1, b0, _ in difflib.SequenceMatcher(None, src, text, autojunk=False).get_opcodes():
                if tag == "equal":
                    for k in range(a1 - a0):
                        pos[a0 + k] = b0 + k
        row = []
        for span in mine:
            start, end, rule = span[0], span[1], span[2]
            if pos is not None:
                if start not in pos or end - 1 not in pos:
                    dropped += 1
                    continue
                start, end = pos[start], pos[end - 1] + 1
                moved += 1
            row.append([start, end, rule])
        if row:
            out[key] = row
    return out, moved, dropped


def build():
    surahs, ajzaa = load_repo_metadata()
    counts = [s["verses"] for s in surahs]
    report = {"verses": 0}

    # --- Arabic text -------------------------------------------------------
    kf = json.loads(npm_files("@quran.ws/text", ["data/hafs.json"])["data/hafs.json"])
    if [s["ayah_count"] for s in kf["surahs"]] != counts or len(counts) != 114 or sum(counts) != 6236:
        raise SystemExit("per-surah verse counts differ from the repo metadata")
    keys = [f"{s['id']}:{a}" for s in surahs for a in range(1, s["verses"] + 1)]
    bounds = kf["ayah_starts"] + [len(kf["words"])]
    # The package keeps pause marks, rub el hizb and sajda signs beside the words. Putting them
    # back is the procedure it documents in layers.text.reattach.
    after, before = {}, {}
    for w, t in kf["marks"]:
        mark = kf["mark_types"][t]
        (after if mark["side"] == "after" else before).setdefault(w, []).append(mark["sign"])
    printed = ["".join(m + " " for m in before.get(i, [])) + w + "".join(after.get(i, []))
               for i, w in enumerate(kf["words"])]
    arabic = [" ".join(printed[bounds[i]:bounds[i + 1]]) for i in range(6236)]
    if not all(t.strip() for t in arabic):
        raise SystemExit("Arabic text is incomplete")
    report["verses"] = len(arabic)

    # --- Cross-check with a second, independent edition -----------------------
    source = json.loads(npm_files("quran-json", ["dist/quran.json"])["dist/quran.json"])
    if [len(s["verses"]) for s in source] != counts or [s["id"] for s in source] != list(range(1, 115)):
        raise SystemExit("per-surah counts differ between the two editions")
    second = [v["text"] for s in source for v in s["verses"]]
    differs, letter_differs = [], []
    for key, mine, other in zip(keys, arabic, second):
        a, b = comparable(mine), comparable(other)
        if a != b:
            differs.append({"ayah": key, "kfgqpc": a, "quran-json": b})
            if letters(a) != letters(b):
                letter_differs.append(key)
    report["cross_check"] = {
        "editions": ["@quran.ws/text@" + NPM["@quran.ws/text"][0], "quran-json@" + NPM["quran-json"][0]],
        "identical_after_normalisation": 6236 - len(differs),
        "sign_or_spacing_differences": differs,
        "letter_differences": letter_differs,
    }
    log(f"cross-check: {6236 - len(differs)}/6236 identical, {len(differs)} sign/spacing differences, "
        f"{len(letter_differs)} letter differences")
    if len(differs) > 20 or letter_differs:
        raise SystemExit("the two Arabic editions disagree; nothing written")

    plain, derived = [], []
    for i, key in enumerate(keys):
        row = kf["rasm_imlai"][bounds[i]:bounds[i + 1]]
        if row and all(w is None for w in row):
            # The release has no plain spelling here; the search index folds the Uthmani text instead.
            plain.append("")
            derived.append(key)
        else:
            plain.append(" ".join(w for w in row if w))

    # --- Structure -----------------------------------------------------------
    start_to_ayah = {w: i for i, w in enumerate(kf["ayah_starts"])}

    def refs(starts):
        out = []
        for w in starts:
            if w in start_to_ayah:
                i = start_to_ayah[w]
            else:  # a division that opens inside an ayah belongs to that ayah
                i = max(k for k, b in enumerate(kf["ayah_starts"]) if b <= w)
            s, a = keys[i].split(":")
            out.append([int(s), int(a)])
        return out

    juz = refs(kf["juz_starts"])
    if juz != [list(j["start"]) for j in ajzaa]:
        raise SystemExit("juz starts differ from islamic/services.py")
    pages = refs(kf["page_starts"])
    sajda_type = next(i for i, m in enumerate(kf["mark_types"]) if m["kind"] == "sajdah")
    sajdas = refs([w for w, t in kf["marks"] if t == sajda_type])
    sajdas_shown = [[int(x) for x in k.split(":")] for k, t in zip(keys, second) if "\u06e9" in t]
    if sajdas != sajdas_shown:
        raise SystemExit(f"sajda ayahs differ between editions: {sajdas} / {sajdas_shown}")
    if len(pages) != 604 or len(juz) != 30 or len(sajdas) != 15:
        raise SystemExit("unexpected number of pages, juz or sajdas")

    out = os.path.join(DATA, "quran")
    dump(os.path.join(out, "ar.json"), {
        "id": "ar-uthmani", "lang": "ar", "dir": "rtl", "name": "مصحف حفص — الرسم العثماني",
        "source": "King Fahd Glorious Quran Printing Complex, UthmanicHafs v3.0, through @quran.ws/text@1.0.0",
        "license": "KFGQPC terms (free use in software) / CC-BY-4.0", "url": "https://github.com/quran-ws/quran-text", "surahs": split(arabic, counts)})
    dump(os.path.join(out, "ar-plain.json"), {
        "id": "ar-imlai", "lang": "ar", "dir": "rtl", "name": "الرسم الإملائي (للبحث فقط)",
        "source": "@quran.ws/text@1.0.0, King Fahd Glorious Quran Printing Complex", "license": "CC-BY-4.0 / KFGQPC terms",
        "note": "Search index only. Empty where the release has no plain spelling.", "surahs": split(plain, counts)})
    first, meta = 0, []
    for s in surahs:
        meta.append({"id": s["id"], "name_ar": s["name_ar"], "name_en": s["name_en"], "meaning_en": s["meaning_en"],
                     "verses": s["verses"], "type": s["type"], "first": first})
        first += s["verses"]
    dump(os.path.join(out, "meta.json"), {
        "verse_count": 6236, "surahs": meta, "juz": juz, "hizb": refs(kf["hizb_starts"]),
        "quarter": refs(kf["rubu_al_hizb_starts"]), "page": pages, "sajda": sajdas,
        "translations": {lang: f"{lang}.json" for lang in TRANSLATIONS},
        "source": "@quran.ws/text@1.0.0 (604-page Madinah mushaf)", "license": "CC-BY-4.0"})
    report["plain_spelling_missing"] = derived

    # --- Translations ----------------------------------------------------------
    packed = npm_files("qurany-js", ["data/meals.json"] + [f"data/meals/{t[0]}.bin" for t in TRANSLATIONS.values()])
    info = {m["id"]: m for m in json.loads(packed["data/meals.json"])}
    for lang, (tid, licence) in TRANSLATIONS.items():
        body = json.loads(zlib.decompress(packed[f"data/meals/{tid}.bin"], -15))
        text = body["text"]
        if len(text) != 6236 or not all(t.strip() for t in text):
            raise SystemExit(f"{tid} is incomplete")
        m = info[tid]
        version = m["version"]
        attribution = (f"Source: QuranEnc.com — {m['name']}, {m['publisher']}, v{version}"
                       if m["source"] == "QuranEnc.com" else f"{m['name']} — public domain")
        dump(os.path.join(out, f"{lang}.json"), {
            "id": tid, "lang": lang, "dir": "rtl" if lang == "ur" else "ltr", "name": m["name"],
            "publisher": m["publisher"], "version": version, "url": m["url"], "license": licence,
            "attribution": attribution, "surahs": split(text, counts),
            "notes": {keys[int(i)]: n for i, n in body["notes"].items()}})
        log(f"ok {tid} v{version or '-'}: 6236 verses, {len(body['notes'])} notes")

    # --- Tajweed -----------------------------------------------------------------
    ann = json.loads(npm_files("@quran.ws/tajweed-annotations", ["uthmani-hafs.json"])["uthmani-hafs.json"])
    rules = json.loads(npm_files("@quran.ws/tajweed-rules", ["rules.json"])["rules.json"])
    edition = json.loads(fetch_sha256(*TAJWEED_EDITION))["ayahs"]
    hukums = {h["id"]: h for h in rules["hukums"]}
    cats = {c["id"]: c for c in rules["categories"]}
    topics = {t["id"]: t for t in rules["topics"]}
    by_id = {r["id"]: r for r in rules["rules"]}
    named = []
    for rid in ann["ruleIds"]:
        r = by_id[rid]
        h = hukums[r["hukum"]]
        topic = topics[cats[h["category"]]["topic"]]
        named.append({"id": rid, "hukum": h["id"], "name_ar": h["label"]["ar"], "case_ar": r["label"]["ar"],
                      "topic": topic["id"], "topic_ar": topic["label"]["ar"], "status": r["status"]})
    spans, moved, dropped = remap_tajweed(ann["spans"], edition, keys, arabic)
    report["tajweed"] = {"spans": sum(map(len, spans.values())), "re_anchored": moved, "dropped": dropped}
    log(f"tajweed: {report['tajweed']}")
    dump(os.path.join(out, "tajweed.json.gz"), {
        "source": "@quran.ws/tajweed-annotations@0.6.0, Quranpedia", "license": "CC-BY-4.0",
        "offsets": "code points in ar.json, end exclusive", "rules": named, "spans": spans})

    # --- Tafsir ------------------------------------------------------------------
    base = f"{RAW}spa5k/tafsir_api/{TAFSIR_COMMIT}/tafsir/ar-tafsir-al-jalalayn/"
    with ThreadPoolExecutor(8) as pool:
        files = list(pool.map(lambda n: fetch(f"{base}{n}.json"), range(1, 115)))
    digest = hashlib.sha256(b"".join(files)).hexdigest()
    if digest != TAFSIR_SHA256:
        raise SystemExit(f"integrity failure for the tafsir files: {digest}")
    tafsir, without = [], []
    for sid, (raw, n) in enumerate(zip(files, counts), 1):
        rows = {x["ayah"]: x["text"] for x in json.loads(raw)}
        if any(a < 1 or a > n for a in rows):
            raise SystemExit("tafsir names an ayah that does not exist")
        tafsir.append([rows.get(a, "") for a in range(1, n + 1)])
        without += [f"{sid}:{a}" for a in range(1, n + 1) if not rows.get(a)]
    report["tafsir_ayahs_without_own_entry"] = len(without)
    dump(os.path.join(out, "tafsir-jalalayn.json.gz"), {
        "id": "jalalayn", "lang": "ar", "dir": "rtl", "name": "تفسير الجلالين",
        "author": "Jalal al-Din al-Mahalli (d. 864 AH) and Jalal al-Din al-Suyuti (d. 911 AH)",
        "source": f"spa5k/tafsir_api@{TAFSIR_COMMIT[:12]}", "license": "Public domain work; files MIT",
        "surahs": tafsir})

    # --- Hadith -------------------------------------------------------------------
    for slug, (name, sha, en, ar, author) in HADITH.items():
        d = json.loads(fetch_sha256(f"{RAW}fawazahmed0/hadith-api/{HADITH_COMMIT}/editions/{name}.min.json", sha))
        rows = [[h["hadithnumber"], h["reference"]["book"], h["text"]] for h in d["hadiths"] if h["text"].strip()]
        report[f"hadith_{slug}"] = {"kept": len(rows), "empty_in_source": len(d["hadiths"]) - len(rows)}
        log(f"ok {slug}: {report[f'hadith_{slug}']}")
        dump(os.path.join(DATA, "hadith", f"{slug}.json.gz"), {
            "id": slug, "name_en": en, "name_ar": ar, "author": author, "grade": "Sahih", "lang": "ar",
            "source": f"fawazahmed0/hadith-api@{HADITH_COMMIT[:12]}", "license": "Public domain work; files Unlicense",
            "sections": d["metadata"]["sections"], "hadiths": rows})

    manifest = {"sources": {n: {"version": v, "url": u, "integrity": i} for n, (v, u, i) in NPM.items()},
                "github": {"spa5k/tafsir_api": TAFSIR_COMMIT, "fawazahmed0/hadith-api": HADITH_COMMIT,
                           "quran-ws/quran-tajweed": TAJWEED_EDITION[0].split("/")[5]},
                "report": report, "files": {}}
    for folder, _, names in os.walk(DATA):
        for n in sorted(names):
            if ".json" in n and n != "manifest.json":
                p = os.path.join(folder, n)
                with open(p, "rb") as f:
                    raw = f.read()
                manifest["files"][os.path.relpath(p, DATA).replace(os.sep, "/")] = {
                    "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest()}
    manifest["files"] = dict(sorted(manifest["files"].items()))
    dump(os.path.join(DATA, "manifest.json"), manifest, pretty=True)
    return check()


def check():
    """Offline verification of the files in the repository. Returns a list of problems."""
    surahs, ajzaa = load_repo_metadata()
    counts = [s["verses"] for s in surahs]
    problems = []
    manifest = read(os.path.join(DATA, "manifest.json"))
    for name, want in manifest["files"].items():
        path = os.path.join(DATA, *name.split("/"))
        if not os.path.isfile(path):
            problems.append(f"missing file {name}")
            continue
        with open(path, "rb") as f:
            if hashlib.sha256(f.read()).hexdigest() != want["sha256"]:
                problems.append(f"checksum differs: {name}")
    for lang in ["ar"] + list(TRANSLATIONS):
        d = read(os.path.join(DATA, "quran", f"{lang}.json"))
        if [len(s) for s in d["surahs"]] != counts:
            problems.append(f"{lang}: verse counts differ from islamic/quran_hadith.py")
        if any(not v.strip() for s in d["surahs"] for v in s):
            problems.append(f"{lang}: empty verse")
    meta = read(os.path.join(DATA, "quran", "meta.json"))
    if meta["juz"] != [list(j["start"]) for j in ajzaa] or len(meta["page"]) != 604:
        problems.append("meta.json: juz or pages are wrong")
    if sum(counts) != 6236 or len(counts) != 114:
        problems.append("repo metadata is not 114 surahs / 6236 verses")
    if manifest["report"]["cross_check"]["letter_differences"]:
        problems.append("letter differences: " + ", ".join(manifest["report"]["cross_check"]["letter_differences"]))
    return problems


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--morphology", metavar="DIR")
    args = ap.parse_args()
    if args.morphology:
        os.makedirs(args.morphology, exist_ok=True)
        path = os.path.join(args.morphology, "quran-morphology.txt")
        with open(path, "wb") as f:
            f.write(fetch_sha256(*MORPHOLOGY))
        print(f"{path}: Quranic Arabic Corpus morphology (GNU GPL, Kais Dukes). Keep it outside MIT-licensed code.")
        return 0
    problems = check() if args.check else build()
    for p in problems:
        print("PROBLEM " + p)
    print("FAILED" if problems else "OK: 114 surahs, 6236 verses, all checksums match")
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main())
