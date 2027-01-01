# Third-party data in `islamic/data/`

The MIT licence of Halal OS covers the code. The texts in this folder keep the
terms below. `manifest.json` records the exact package version, the integrity
value and the SHA-256 of every file. Rebuild with `python3 tools/vendor_quran.py`;
verify offline with `python3 tools/vendor_quran.py --check`.

| File | Work | Obtained from | Terms |
| --- | --- | --- | --- |
| `quran/ar.json`, `quran/ar-plain.json` | Quran, Hafs, Uthmani script and plain spelling. King Fahd Glorious Quran Printing Complex (UthmanicHafs v3.0 and v2.0) | npm `@quran.ws/text` 1.0.0 | The Complex allows free use in software, websites and digital publishing. The package adds CC BY 4.0 on its own derivation. Credit: quran-text by quran-ws, https://github.com/quran-ws/quran-text |
| `quran/meta.json` | Pages, juz, hizb, quarters, sajda verses of the 604-page Madinah mushaf | npm `@quran.ws/text` 1.0.0 | CC BY 4.0, same credit |
| `quran/en.json` | Saheeh International, v1.1.2, Noor International Center | QuranEnc.com through npm `qurany-js` 0.0.7 | QuranEnc terms, see below |
| `quran/fr.json` | Muhammad Hamidullah, v1.0.5 | QuranEnc.com through npm `qurany-js` 0.0.7 | QuranEnc terms, see below |
| `quran/id.json` | Indonesian Ministry of Religious Affairs, v1.0.1 | QuranEnc.com through npm `qurany-js` 0.0.7 | QuranEnc terms, see below |
| `quran/ur.json` | Kanzul Iman, Ahmed Raza Khan (d. 1921; published 1911) | npm `qurany-js` 0.0.7 | Public domain |
| `quran/tajweed.json.gz` | Tajweed annotations and rule names, Copyright (c) 2026 Quranpedia | npm `@quran.ws/tajweed-annotations` and `@quran.ws/tajweed-rules` 0.6.0 | CC BY 4.0, https://creativecommons.org/licenses/by/4.0/. Changed: offsets moved onto `ar.json`, two spans that did not map were left out |
| `quran/tafsir-jalalayn.json.gz` | Tafsir al-Jalalayn, Jalal al-Din al-Mahalli (d. 864 AH) and Jalal al-Din al-Suyuti (d. 911 AH), Arabic | GitHub `spa5k/tafsir_api`, commit in `manifest.json` | Public domain work; repository MIT, Copyright (c) 2023 Spark |
| `hadith/bukhari.json.gz`, `hadith/muslim.json.gz` | Arabic text of Sahih al-Bukhari (d. 256 AH) and Sahih Muslim (d. 261 AH) | GitHub `fawazahmed0/hadith-api`, commit in `manifest.json` | Public domain works; repository Unlicense |

## QuranEnc.com terms

QuranEnc.com permits republication when the text is not changed, the publisher
and QuranEnc.com are named, the version number is stated, footnotes stay with the
text, newer versions replace older ones and no improper advertising accompanies
it. These conditions are quoted from the source notes of `qurany-js` and
`noble-quran`; the site itself was not reachable when this file was written.
Any screen that shows one of these translations must show the `attribution`
string stored in its file.

## Left out on purpose

- The en, fr and ur translations inside npm `quran-json`: taken from Tanzil.net,
  whose translation page limits them to non-commercial use.
- English hadith translations: the circulating ones are under copyright.
- Word-by-word English glosses: no package with a clear redistribution licence was found.
- The Quranic Arabic Corpus morphology is GNU GPL. `tools/vendor_quran.py --morphology DIR`
  downloads it for a user who wants it; it is never stored in this repository.

## Comparison of two Arabic editions

`ar.json` was compared with npm `quran-json` 3.1.2 after removing pause marks,
tatweel and the encoding difference of tanwin: 6229 of 6236 verses are
identical, and no letter differs in the other seven. They differ in the encoding
of a hamza (2:72, 35:43), a space (27:20, 36:22, 37:164, 41:47) and the position
of the small sin (52:37). Halal OS keeps the King Fahd Complex form.
