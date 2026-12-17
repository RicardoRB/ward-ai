#!/usr/bin/env python3
"""Reads the `time` outputs of benchmark/cost-vs-release.sh, writes the table and checks the limits (#1288).

    cost_vs_release.py <results-dir> <report.md>      exits 1 when a scenario is over the limit

A result file is `<scenario>.<tag>.time` (tag: old, new or clippy), one `time` record per run, appended in
run order. GNU `time -v` (CI) and BSD `time -l` (macOS smoke runs) are read.
"""
import re
import statistics
import sys
from pathlib import Path

# The limit of #1218: the branch may cost 10 % more than the last release ...
LIMIT_PERCENT = 10
# ... plus the fixed cost of loading the standard library for the compiler facts of a Rust file, which the
# owner accepted on #1274 (see #1218): about 250 MB of peak memory and 0.7 s of CPU for each run that
# analyses a Rust file. Every scenario here analyses Rust files.
ALLOWANCE_RSS_MB = 250
ALLOWANCE_CPU_S = 0.7


def parse_time(text):
    """The runs of a `time` output as (user_seconds, wall_seconds, peak_rss_mb) tuples."""
    runs, cur = [], None
    for line in text.splitlines():
        gnu_user = re.match(r"\s*User time \(seconds\): ([\d.]+)", line)
        gnu_wall = re.match(r"\s*Elapsed \(wall clock\) time .*: ([\d:.]+)\s*$", line)
        gnu_rss = re.match(r"\s*Maximum resident set size \(kbytes\): (\d+)", line)
        bsd = re.match(r"\s*([\d.]+)\s+real\s+([\d.]+)\s+user\s+([\d.]+)\s+sys", line)
        bsd_rss = re.match(r"\s*(\d+)\s+maximum resident set size", line)
        if line.strip().startswith("Command being timed"):
            cur = {}
            runs.append(cur)
        elif bsd:
            cur = {"wall": float(bsd.group(1)), "user": float(bsd.group(2))}
            runs.append(cur)
        elif cur is None:
            continue
        elif gnu_user:
            cur["user"] = float(gnu_user.group(1))
        elif gnu_wall:
            cur["wall"] = sum(float(p) * 60**i for i, p in enumerate(reversed(gnu_wall.group(1).split(":"))))
        elif gnu_rss:
            cur["rss"] = int(gnu_rss.group(1)) / 1024
        elif bsd_rss:
            cur["rss"] = int(bsd_rss.group(1)) / 1048576
    return [(r["user"], r["wall"], r["rss"]) for r in runs if {"user", "wall", "rss"} <= r.keys()]


def with_clippy(old, clippy):
    """The last release plus the lint process, run by run: the CPU and the time add up, the peak is the larger."""
    return [(a[0] + b[0], a[1] + b[1], max(a[2], b[2])) for a, b in zip(old, clippy)]


def stats(runs, column):
    values = [r[column] for r in runs]
    return statistics.median(values), min(values), max(values)


def limit(old_median, allowance):
    return old_median * (1 + LIMIT_PERCENT / 100) + allowance


def check(old, new):
    """The failures of one scenario: one text per measure whose median is over the limit."""
    failures = []
    for column, name, unit, allowance in ((0, "user CPU", "s", ALLOWANCE_CPU_S), (2, "peak memory", "MB", ALLOWANCE_RSS_MB)):
        old_median, new_median = stats(old, column)[0], stats(new, column)[0]
        cap = limit(old_median, allowance)
        if new_median > cap:
            failures.append(f"{name}: branch {new_median:.1f} {unit} > limit {cap:.1f} {unit} "
                            f"(0.13.1 {old_median:.1f} {unit} + {LIMIT_PERCENT} % + allowance {allowance} {unit})")
    return failures


def cell(runs, column, digits):
    median, low, high = stats(runs, column)
    return f"{median:.{digits}f} ({low:.{digits}f}-{high:.{digits}f})"


def report(series):
    """(markdown, failures) for `series`: {scenario: {tag: [runs]}}."""
    lines = ["| Scenario | Binary | Runs | User CPU s | Wall s | Peak memory MB |", "|---|---|---|---|---|---|"]
    failures = []
    for scenario in sorted(series):
        tags = series[scenario]
        rows = [("0.13.1", tags.get("old")), ("branch", tags.get("new"))]
        if tags.get("old") and tags.get("clippy"):
            rows.append(("0.13.1 + clippy", with_clippy(tags["old"], tags["clippy"])))
        for name, runs in rows:
            if runs:
                lines.append(f"| {scenario} | {name} | {len(runs)} | {cell(runs, 0, 2)} | {cell(runs, 1, 2)} | {cell(runs, 2, 0)} |")
        if tags.get("old") and tags.get("new"):
            failures += [f"{scenario}: {f}" for f in check(tags["old"], tags["new"])]
        else:
            failures.append(f"{scenario}: no runs of both binaries")
    lines += ["", "Median (min-max). The limit is the median of 0.13.1 + "
              f"{LIMIT_PERCENT} % + {ALLOWANCE_CPU_S} s CPU and {ALLOWANCE_RSS_MB} MB of memory (#1218, #1274).", ""]
    lines += ["Over the limit:"] + [f"- {f}" for f in failures] if failures else ["Within the limit in every scenario."]
    return "\n".join(lines) + "\n", failures


def read_series(directory):
    series = {}
    for path in sorted(Path(directory).glob("*.time")):
        scenario, tag = path.name[: -len(".time")].rsplit(".", 1)
        series.setdefault(scenario, {})[tag] = parse_time(path.read_text())
    return series


if __name__ == "__main__":
    markdown, failed = report(read_series(sys.argv[1]))
    Path(sys.argv[2]).write_text(markdown)
    print(markdown)
    sys.exit(1 if failed else 0)
