#!/usr/bin/env python3
"""The logic of the mutation jobs of .github/workflows/rust.yml (#1433). Tested by test_mutants.py.

    mutants.py scope  --event E [--base-ref B] [--before SHA] [--point FILE] [--base REV] --out DIR
        what to mutate: writes DIR/change.diff and DIR/scope.json
    mutants.py plan   --dir DIR [--list FILE]
        draws the sample from `cargo mutants --list --json --in-diff DIR/change.diff` and deals it to the shards:
        writes DIR/plan.json and DIR/shard-<n>/previously_caught.txt
    mutants.py collect --outcomes FILE --out FILE
        what a shard uploads: each mutant's name, package, result and seconds
    mutants.py report --dir DIR --results DIR --weighted FILE --summary FILE
        says how many mutants ran of how many, and writes the outcomes the cargo-mutants gate scores;
        exits 1 when a planned mutant has no result
    mutants.py note   --gate-output FILE --summary FILE
        appends the gate's verdict to the summary

No score is decided here: the cargo-mutants gate of ward.toml applies the minimums.
"""
import argparse
import glob
import json
import os
import re
import subprocess
import sys
from pathlib import Path

# The shards of a push, a pull request or a nightly run, and of a manual run of the whole workspace.
SHARDS = 8
FULL_SHARDS = 48
# The limit of a shard job (`timeout-minutes` of rust.yml; test_mutants.py compares them).
LIMIT_MINUTES = 150
# cargo-mutants is stopped here, so the shard still uploads what it ran; the check then fails as incomplete.
DEADLINE_SECONDS = 135 * 60
# What the sample may take in one shard by the estimates below. The rest of the deadline is for a slow
# runner, hung mutants (each is stopped at a multiple of the baseline test time) and errors of the estimates.
PLANNED_SECONDS = 95 * 60
# A package has this many mutants in a sample, or all it has.
MINIMUM_PER_PACKAGE = 10

# Per package: (seconds of one shard for each mutant, seconds of the baseline build and test of the package).
# A shard runs 2 mutants at a time, so a mutant costs half of its build and test.
# Source: run 53229015962 of rust.yml (2027-01-02, ubuntu-24.04, without debug information, 161 mutants of the
# change from 0.14.0 to 0.14.1): "Seconds per mutant" of its summary halved, and the "Unmutated baseline" lines
# of its shard logs. Rounded up, ward-lang-rust the most: its shards ranged from 380 to 720 seconds a mutant.
# The summary of every run shows the seconds per mutant again; raise a figure that they pass.
COSTS = {
    "ward-analysis-api": (5, 60),
    "ward-analysis-engine": (50, 250),
    "ward-cli": (200, 1500),
    # The frontend crates take the figure measured for the one crate they were divided from (#1430).
    "ward-frontend": (70, 200),
    "ward-frontend-core": (70, 200),
    "ward-frontend-node": (70, 200),
    "ward-lang-csharp": (30, 150),
    "ward-lang-jvm": (35, 150),
    "ward-lang-node": (20, 100),
    "ward-lang-python": (20, 100),
    "ward-lang-rust": (600, 1100),
    "ward-lang-swift": (15, 120),
    "ward-native-gates": (10, 100),
}
# A package with no measurement, such as a new one.
DEFAULT_COST = (120, 600)
# The gate reads one outcome per mutant, so the sample is repeated in proportion to the change, up to this many.
WEIGHTED_OUTCOMES = 300_000
EQUIVALENT_MUTANTS = "mutants-equivalent.txt"
VERSION_BRANCH = re.compile(r"^(\d+)\.(\d+)\.(\d+)$")


# --- what to mutate ---

def git(*args, check=True):
    result = subprocess.run(["git", *args], capture_output=True, text=True, check=check)
    return result.stdout.strip() if result.returncode == 0 else None


def release_branch(branches, tags):
    """The highest `X.Y.Z` branch when it has no tag `vX.Y.Z`: the release being prepared."""
    versions = [(tuple(map(int, m.groups())), name) for name in branches if (m := VERSION_BRANCH.match(name))]
    if not versions:
        return None
    newest = max(versions)[1]
    return None if f"v{newest}" in tags else newest


def commit_of(revision):
    return git("rev-parse", "-q", "--verify", f"{revision}^{{commit}}", check=False) if revision else None


def nightly_scope(point):
    """The release branch and the commit its last complete nightly run ended at; the first time, its fork point."""
    branches = [line.removeprefix("origin/") for line in git("for-each-ref", "--format=%(refname:short)", "refs/remotes/origin").splitlines()]
    branch = release_branch(branches, set(git("tag").split()))
    if branch is None:
        return {"head": None, "base": None, "reason": "no release branch is being prepared"}
    head = git("rev-parse", f"origin/{branch}")
    last = commit_of(point.get("sha")) if point.get("branch") == branch else None
    if last and git("merge-base", "--is-ancestor", last, head, check=False) is not None:
        return {"head": head, "base": last, "branch": branch, "since": "the last nightly run"}
    return {"head": head, "base": git("merge-base", "origin/main", head), "branch": branch, "since": "the branch left main"}


def change_scope(event, base_ref, before):
    """A pull request or a push: the Rust lines it changes."""
    # A pull request checks out its merge with the base, whose second parent is the head.
    head = "HEAD^2" if event == "pull_request" else "HEAD"
    # Into main (a release) the whole branch differs, so only the last push counts, as on the branch.
    if base_ref and base_ref != "main":
        base = git("merge-base", f"origin/{base_ref}", "HEAD")
    elif not base_ref and commit_of("HEAD^2"):  # a merge: what it adds
        base = "HEAD^2"
    else:
        base = commit_of(before) or f"{head}~1"
    since = "the branch left its base" if base_ref and base_ref != "main" else "the last push"
    return {"head": git("rev-parse", head), "base": git("rev-parse", base), "since": since}


def scope(args):
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    point = json.loads(Path(args.point).read_text()) if args.point and Path(args.point).is_file() else {}
    found = nightly_scope(point) if args.event == "schedule" else change_scope(args.event, args.base_ref, args.before)
    if args.base:
        found.update(base=git("rev-parse", f"{args.base}^{{commit}}"), since=args.base)
    diff = ""
    files = []
    if found["base"]:
        diff = subprocess.run(["git", "diff", found["base"], found["head"], "--", "*.rs"], capture_output=True, check=True).stdout
        files = git("diff", "--name-only", found["base"], found["head"], "--", "*.rs").split()
    (out / "change.diff").write_bytes(diff or b"")
    found.update(event=args.event, rust_files=len(files))
    (out / "scope.json").write_text(json.dumps(found, indent=1))
    print(json.dumps(found))


# --- the sample ---

def cost_of(package):
    return COSTS.get(package, DEFAULT_COST)


def spread(names, count):
    """`count` of `names`, taken at equal distances over all of them."""
    return [names[(2 * i + 1) * len(names) // (2 * count)] for i in range(count)]


def shares(totals, fraction, minimum):
    """The mutants of each package in a sample of `fraction` of the change."""
    return {package: min(total, max(minimum, round(fraction * total))) for package, total in totals.items()}


def pack(counts, capacity):
    """Deals the packages to shards in name order, each shard paying the baseline of every package it holds.
    Returns the shards as {package: mutants}, or None when SHARDS shards of `capacity` seconds are not enough."""
    shards, shard, load = [], {}, 0
    for package in sorted(counts):
        seconds, baseline = cost_of(package)
        left = counts[package]
        while left:
            fit = int((capacity - load - baseline) // seconds)
            if fit < 1:
                if not shard:
                    return None
                shards.append(shard)
                shard, load = {}, 0
                continue
            take = min(left, fit)
            shard[package] = take
            load += baseline + take * seconds
            left -= take
    if shard:
        shards.append(shard)
    return shards if len(shards) <= SHARDS else None


def highest(low, high, fits):
    """The highest value of [low, high] that fits, by bisection; `low` fits."""
    if fits(high):
        return high
    for _ in range(40):
        middle = (low + high) / 2
        low, high = (middle, high) if fits(middle) else (low, middle)
    return low


def allocate(totals):
    """The mutants of each package that run, and the capacity of a shard: the largest share of the change that
    fits, dealt so that the slowest shard is as short as it can be."""
    minimum = MINIMUM_PER_PACKAGE
    while minimum > 1 and pack(shares(totals, 0, minimum), PLANNED_SECONDS) is None:
        minimum -= 1
    fraction = highest(0, 1, lambda value: pack(shares(totals, value, minimum), PLANNED_SECONDS) is not None)
    counts = shares(totals, fraction, minimum)
    if pack(counts, PLANNED_SECONDS) is None:
        raise SystemExit("one mutant per package does not fit the shards: raise SHARDS or correct COSTS")
    low, high = 0, PLANNED_SECONDS
    while high - low > 1:
        middle = (low + high) // 2
        low, high = (low, middle) if pack(counts, middle) is not None else (middle, high)
    return counts, high, minimum


def make_plan(mutants):
    """The plan of a change with these mutants, each {name, package}, in the order of `cargo mutants --list`."""
    names = {}
    for mutant in mutants:
        names.setdefault(mutant["package"], []).append(mutant["name"])
    totals = {package: len(found) for package, found in names.items()}
    if not totals:
        return {"mode": "none", "totals": {}, "shards": []}
    counts, capacity, minimum = allocate(totals)
    queues = {package: spread(names[package], counts[package]) for package in totals}
    shards = []
    for quota in pack(counts, capacity):
        shard = {"mutants": [], "seconds": sum(cost_of(p)[1] + n * cost_of(p)[0] for p, n in quota.items())}
        for package, number in quota.items():
            shard["mutants"] += [{"name": name, "package": package} for name in queues[package][:number]]
            queues[package] = queues[package][number:]
        shards.append(shard)
    mode = "whole" if counts == totals else "sample"
    return {"mode": mode, "totals": totals, "minimum_per_package": minimum, "shards": shards}


def parse_list(text):
    """The mutants of `cargo mutants --list --json`. With none it writes only INFO lines to stdout; anything
    else is not read as "no mutant"."""
    plain = re.sub(r"\x1b\[[0-9;]*m", "", text).strip()
    if plain.startswith("["):
        return json.loads(plain)
    if all(line.strip().startswith("INFO ") for line in plain.splitlines()):
        return []
    raise SystemExit(f"cargo mutants did not list the mutants:\n{plain[:2000]}")


def plan(args):
    directory = Path(args.dir)
    scoped = json.loads((directory / "scope.json").read_text())
    if scoped["event"] == "workflow_dispatch":
        made = {"mode": "full", "totals": {}, "shards": []}
        indexes = list(range(FULL_SHARDS))
    else:
        # No file: the diff is empty, so cargo mutants did not run.
        mutants = parse_list(Path(args.list).read_text()) if args.list and Path(args.list).is_file() else []
        if not mutants and (directory / "change.diff").stat().st_size and not Path(args.list).is_file():
            raise SystemExit("there is a change but no list of its mutants")
        made = make_plan(mutants)
        indexes = list(range(len(made["shards"])))
        chosen = [{m["name"] for m in shard["mutants"]} for shard in made["shards"]]
        for index, own in enumerate(chosen):
            # cargo-mutants has no option to run a list of mutants, and `--re` does not filter the ones that
            # delete a struct field (27.1.0); `--iterate` skips every name this file lists.
            shard = directory / f"shard-{index}"
            shard.mkdir(parents=True, exist_ok=True)
            (shard / "previously_caught.txt").write_text("".join(f"{m['name']}\n" for m in mutants if m["name"] not in own), encoding="utf-8")
    (directory / "plan.json").write_text(json.dumps({**made, "scope": scoped}))
    ran = sum(len(shard["mutants"]) for shard in made["shards"])
    print(f"mode={made['mode']} mutants={ran} of {sum(made['totals'].values())} shards={len(indexes)}")
    for name, value in (("mode", made["mode"]), ("shards", json.dumps(indexes, separators=(",", ":")))):
        output(name, value)


def output(name, value):
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
            file.write(f"{name}={value}\n")


# --- the results ---

def collect(args):
    source = Path(args.outcomes)
    found = json.loads(source.read_text())["outcomes"] if source.is_file() else []
    kept = [
        {
            "scenario": {"Mutant": {key: o["scenario"]["Mutant"][key] for key in ("name", "package")}},
            "summary": o["summary"],
            "seconds": round(sum(phase.get("duration", 0) for phase in o.get("phase_results", []))),
        }
        for o in found
        if isinstance(o.get("scenario"), dict)
    ]
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(json.dumps({"outcomes": kept}))
    print(f"{len(kept)} mutants")


def result_files(results):
    # download-artifact puts a single artifact straight into the directory, several into one directory each.
    return sorted(glob.glob(os.path.join(results, "**", "outcomes.json"), recursive=True))


def read_results(results):
    return [outcome for file in result_files(results) for outcome in json.loads(Path(file).read_text())["outcomes"]]


def tally(outcomes):
    """Per package: ran, caught, missed, timeout, unviable, seconds."""
    kinds = {"CaughtMutant": "caught", "MissedMutant": "missed", "Timeout": "timeout", "Unviable": "unviable"}
    packages = {}
    for outcome in outcomes:
        row = packages.setdefault(outcome["scenario"]["Mutant"]["package"], dict.fromkeys(["ran", "seconds", *kinds.values()], 0))
        row["ran"] += 1
        row["seconds"] += outcome.get("seconds", 0)
        if outcome["summary"] in kinds:
            row[kinds[outcome["summary"]]] += 1
    return packages


def weigh(outcomes, totals):
    """The outcomes of a sample repeated so that each package has its weight in the change: the total score of
    the gate is then that of the change, and each package keeps the exact score of its own sample. Each mutant
    comes once before any copy, so the survivors the gate names first are different ones."""
    ran = {package: row["ran"] for package, row in tally(outcomes).items()}
    if all(ran[package] == totals.get(package) for package in ran):
        return outcomes
    scale = max(1, min(100, WEIGHTED_OUTCOMES // sum(totals.values())))
    copies = []
    for outcome in outcomes:
        package = outcome["scenario"]["Mutant"]["package"]
        copies += [outcome] * (max(1, round(scale * totals[package] / ran[package])) - 1)
    return outcomes + copies


def score(row):
    viable = row["caught"] + row["missed"] + row["timeout"]
    return f"{100 * (row['caught'] + row['timeout']) // viable}%" if viable else "-"


def table(packages, totals):
    lines = ["| Package | In the change | Ran | Caught | Missed | Timeout | Unviable | Caught or timeout | Seconds per mutant |", "|---|---|---|---|---|---|---|---|---|"]
    for package in sorted(set(packages) | set(totals)):
        row = packages.get(package) or dict.fromkeys(["ran", "caught", "missed", "timeout", "unviable", "seconds"], 0)
        seconds = row["seconds"] // row["ran"] if row["ran"] else "-"
        cells = [package, totals.get(package, "-"), row["ran"], row["caught"], row["missed"], row["timeout"], row["unviable"], score(row), seconds]
        lines.append("| " + " | ".join(map(str, cells)) + " |")
    return "\n".join(lines)


def weighted_total(outcomes, totals):
    """The score of the whole change as the gate sees it, before mutants-equivalent.txt."""
    packages = tally(weigh(outcomes, totals))
    return score({key: sum(row[key] for row in packages.values()) for key in ("caught", "missed", "timeout")})


def describe(scoped):
    if not scoped.get("head"):
        return ""
    branch = f"branch {scoped['branch']}, " if scoped.get("branch") else ""
    return f"Scope: {branch}`{scoped['base'][:9]}..{scoped['head'][:9]}` (since {scoped['since']}).\n\n"


def nothing_ran(scoped):
    """Why a run has no mutant."""
    if scoped.get("reason"):
        return scoped["reason"]
    if not scoped.get("rust_files"):
        return f"no Rust code changed since {scoped['since']}"
    return f"the {scoped['rust_files']} changed Rust files hold no mutant (test code, or code that cargo-mutants does not mutate)"


def summarize_full(outcomes, shards):
    """A run of the whole workspace has no list of planned mutants, so only a missing shard shows what is lost."""
    head = "## Mutation check\n\n"
    if shards != FULL_SHARDS:
        head += f"**INCOMPLETE, there is no score:** {shards} of the {FULL_SHARDS} shards reported, with {len(outcomes)} mutants.\n\n"
    else:
        head += f"Ran {len(outcomes)} mutants of the whole workspace.\n\n"
    packages = tally(outcomes)
    return head + table(packages, {package: row["ran"] for package, row in packages.items()}) + "\n", shards == FULL_SHARDS


def summarize(made, outcomes):
    """The summary of a change, and whether every planned mutant has a result."""
    scoped, totals = made["scope"], made["totals"]
    head = "## Mutation check\n\n" + describe(scoped)
    if made["mode"] == "none":
        return head + f"**No mutant ran:** {nothing_ran(scoped)}.\n", True
    planned = [mutant["name"] for shard in made["shards"] for mutant in shard["mutants"]]
    done = {outcome["scenario"]["Mutant"]["name"] for outcome in outcomes}
    missing = [name for name in planned if name not in done]
    total = sum(totals.values())
    if missing:
        head += f"**INCOMPLETE, there is no score:** ran {len(planned) - len(missing)} of the {len(planned)} planned mutants ({total} in the change). A shard was lost or ran out of time.\n\n"
    elif made["mode"] == "whole":
        head += f"Ran {len(planned)} of {total} mutants: the whole change.\n\n"
    else:
        head += (f"Ran {len(planned)} of {total} mutants: a sample spread evenly over each package, at least {made['minimum_per_package']} of each. "
                 "The gate scores the total with each package weighted by its mutants in the change.\n\n")
    total_line = ""
    if not missing and made["mode"] == "sample":
        total_line = f"\nTotal, weighted by the mutants of each package in the change: **{weighted_total(outcomes, totals)}** (before mutants-equivalent.txt).\n"
    return head + table(tally(outcomes), totals) + "\n" + total_line, not missing


def report(args):
    directory = Path(args.dir)
    made = json.loads((directory / "plan.json").read_text())
    outcomes = read_results(args.results)
    if made["mode"] == "full":
        text, complete = summarize_full(outcomes, len(result_files(args.results)))
    else:
        text, complete = summarize(made, outcomes)
    with open(args.summary, "a", encoding="utf-8") as file:
        file.write(text)
    print(text)
    weighted = outcomes if made["mode"] in ("full", "none") else weigh(outcomes, made["totals"])
    Path(args.weighted).parent.mkdir(parents=True, exist_ok=True)
    Path(args.weighted).write_text(json.dumps({"outcomes": weighted}, separators=(",", ":")))
    viable = sum(1 for outcome in outcomes if outcome["summary"] != "Unviable")
    output("viable", viable)
    output("complete", "true" if complete else "false")
    return 0 if complete else 1


def verdict(text):
    """The status and summary of each check of `ward check --format json`; any other output as it is."""
    try:
        return "\n".join(f"**{check['status']}** {check.get('summary') or ''}".rstrip() for check in json.loads(text)["checks"])
    except (ValueError, KeyError, TypeError):
        return f"```\n{text.strip()[-4000:]}\n```"


def note(args):
    text = verdict(Path(args.gate_output).read_text(errors="replace"))
    with open(args.summary, "a", encoding="utf-8") as file:
        file.write(f"\n### The cargo-mutants gate\n\n{text}\n")
    print(text)


def main(argv):
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(required=True)
    for name, run, options in (
        ("scope", scope, ["--event", "--base-ref", "--before", "--point", "--base", "--out"]),
        ("plan", plan, ["--dir", "--list"]),
        ("collect", collect, ["--outcomes", "--out"]),
        ("report", report, ["--dir", "--results", "--weighted", "--summary"]),
        ("note", note, ["--gate-output", "--summary"]),
    ):
        command = commands.add_parser(name)
        command.set_defaults(run=run)
        for option in options:
            command.add_argument(option, default="")
    args = parser.parse_args(argv)
    return args.run(args) or 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
