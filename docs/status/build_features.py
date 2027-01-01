#!/usr/bin/env python3
"""Recompute completion percentages from features.json.

Each planned feature scores 1 (does the job for real), 0.5 (logic, generated
config or a partial version) or 0 (absent). An area is the mean of its
features; the total is the mean over every feature.
"""
import json
import pathlib

HERE = pathlib.Path(__file__).parent


def pct(features, key):
    return round(100 * sum(f[key] for f in features) / len(features), 1)


def main():
    data = json.loads((HERE / "features.json").read_text(encoding="utf-8"))
    for group in ("areas", "milestones"):
        rows = data[group] if group == "areas" else [{"name": "milestones", "features": data[group]}]
        for row in rows:
            fs = row["features"]
            print(f"{row['name']:<28} {len(fs):>3}  {pct(fs, 'baseline'):>5}% -> {pct(fs, 'now'):>5}%")
    every = [f for a in data["areas"] for f in a["features"]]
    print(f"{'TOTAL':<28} {len(every):>3}  {pct(every, 'baseline'):>5}% -> {pct(every, 'now'):>5}%")


if __name__ == "__main__":
    main()
