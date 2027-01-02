"""Offline tests of mutants.py (#1433): `python3 -m unittest discover -s .github/scripts -p 'test_*.py'`."""
import contextlib
import io
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import mutants

WORKFLOW = (Path(__file__).resolve().parent.parent / "workflows" / "rust.yml").read_text(encoding="utf-8")


def change(**packages):
    """Mutants as `cargo mutants --list --json` gives them, in source order."""
    return [{"name": f"crates/{p}/src/lib.rs:{line}:1: replace f{line}", "package": p.replace("_", "-")} for p, count in packages.items() for line in range(count)]


def outcome(name, package, summary):
    return {"scenario": {"Mutant": {"name": name, "package": package}}, "summary": summary}


def planned(plan):
    return [mutant for shard in plan["shards"] for mutant in shard["mutants"]]


def per_package(found):
    counts = {}
    for mutant in found:
        counts[mutant["package"]] = counts.get(mutant["package"], 0) + 1
    return counts


# The mutants of each package in the change from 0.14.0 to 0.14.1.
RELEASE = dict(ward_analysis_api=141, ward_analysis_engine=2455, ward_cli=630, ward_frontend=3084, ward_lang_csharp=2736,
               ward_lang_jvm=6933, ward_lang_node=4392, ward_lang_python=3319, ward_lang_rust=4440, ward_lang_swift=2676, ward_native_gates=16)


class SampleTest(unittest.TestCase):
    def test_a_release_too_large_is_sampled_within_the_planned_time_of_every_shard(self):
        made = mutants.make_plan(change(**RELEASE))

        self.assertEqual(made["mode"], "sample")
        self.assertLessEqual(len(made["shards"]), mutants.SHARDS)
        for shard in made["shards"]:
            self.assertLessEqual(shard["seconds"], mutants.PLANNED_SECONDS)
        self.assertGreater(len(planned(made)), 100)
        self.assertEqual(sum(made["totals"].values()), 30822)

    def test_the_same_change_always_gives_the_same_sample(self):
        self.assertEqual(mutants.make_plan(change(**RELEASE)), mutants.make_plan(change(**RELEASE)))

    def test_the_sample_is_spread_over_the_whole_package_and_not_its_first_mutants(self):
        taken = mutants.spread(list(range(1000)), 10)

        self.assertEqual(taken, [50, 150, 250, 350, 450, 550, 650, 750, 850, 950])
        self.assertEqual(mutants.spread([1, 2, 3], 3), [1, 2, 3])

    def test_every_package_has_the_same_share_and_a_small_one_a_minimum_or_all(self):
        made = mutants.make_plan(change(ward_lang_jvm=5000, ward_lang_node=2500, ward_analysis_api=40, ward_native_gates=4))
        counts = per_package(planned(made))

        self.assertEqual(counts["ward-native-gates"], 4)
        self.assertEqual(counts["ward-analysis-api"], mutants.MINIMUM_PER_PACKAGE)
        self.assertAlmostEqual(counts["ward-lang-jvm"] / counts["ward-lang-node"], 2, delta=0.1)

    def test_a_change_that_fits_is_mutated_whole(self):
        everything = change(ward_analysis_engine=30, ward_lang_node=50)

        made = mutants.make_plan(everything)

        self.assertEqual(made["mode"], "whole")
        self.assertEqual(sorted(m["name"] for m in planned(made)), sorted(m["name"] for m in everything))

    def test_a_change_without_mutants_plans_none(self):
        self.assertEqual(mutants.make_plan([])["mode"], "none")

    def test_a_listing_without_mutants_is_empty_and_anything_else_is_an_error(self):
        self.assertEqual(mutants.parse_list("\x1b[32m INFO\x1b[0m No mutants to filter\n"), [])
        self.assertEqual(mutants.parse_list('[{"name": "a"}]\n'), [{"name": "a"}])
        with self.assertRaises(SystemExit):
            mutants.parse_list("WARN Diff content doesn't match source file\n")


class WeightTest(unittest.TestCase):
    """The total the gate computes from the weighted outcomes is that of the whole change."""

    def sample(self):
        # 10 of 1000 mutants of `big`, 9 caught; all 10 of `small`, 2 caught.
        big = [outcome(f"b{i}", "big", "CaughtMutant" if i < 9 else "MissedMutant") for i in range(10)]
        small = [outcome(f"s{i}", "small", "CaughtMutant" if i < 2 else "MissedMutant") for i in range(10)]
        return big + small

    def score(self, outcomes, package=None):
        row = [o for o in outcomes if package in (None, o["scenario"]["Mutant"]["package"]) and o["summary"] != "Unviable"]
        return sum(o["summary"] != "MissedMutant" for o in row) / len(row)

    def test_the_extra_mutants_of_a_small_package_do_not_move_the_total(self):
        weighted = mutants.weigh(self.sample(), {"big": 1000, "small": 10})

        self.assertAlmostEqual(self.score(weighted), (900 + 2) / 1010, places=3)
        self.assertEqual(self.score(weighted, "big"), 0.9)
        self.assertEqual(self.score(weighted, "small"), 0.2)

    def test_the_first_outcomes_stay_the_mutants_that_ran_once_each(self):
        self.assertEqual(mutants.weigh(self.sample(), {"big": 1000, "small": 10})[:20], self.sample())

    def test_unviable_mutants_keep_their_place_in_the_weight_and_count_for_no_score(self):
        outcomes = [outcome("a", "p", "CaughtMutant"), outcome("b", "p", "Unviable"), outcome("c", "q", "MissedMutant")]

        weighted = mutants.weigh(outcomes, {"p": 200, "q": 100})

        # p has an estimated 100 viable mutants, all caught; q 100, none caught.
        self.assertAlmostEqual(self.score(weighted), 0.5, places=3)

    def test_a_whole_change_is_scored_as_it_ran(self):
        self.assertEqual(mutants.weigh(self.sample(), {"big": 10, "small": 10}), self.sample())


class ReportTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        self.addCleanup(self.directory.cleanup)

    def report(self, made, shards, nested=True):
        (self.root / "plan.json").write_text(json.dumps(made))
        for index, outcomes in enumerate(shards):
            shard = self.root / "results" / (f"mutants-shard-{index}" if nested else "")
            shard.mkdir(parents=True, exist_ok=True)
            (shard / "outcomes.json").write_text(json.dumps({"outcomes": outcomes}))
        with contextlib.redirect_stdout(io.StringIO()):
            code = mutants.main(["report", "--dir", str(self.root), "--results", str(self.root / "results"),
                                 "--weighted", str(self.root / "weighted" / "outcomes.json"), "--summary", str(self.root / "summary.md")])
        return code, (self.root / "summary.md").read_text()

    def sampled(self):
        made = mutants.make_plan(change(ward_lang_rust=300))
        made["scope"] = {"head": "a" * 40, "base": "b" * 40, "since": "the last push", "rust_files": 1}
        outcomes = [[outcome(m["name"], m["package"], "CaughtMutant") for m in shard["mutants"]] for shard in made["shards"]]
        return made, outcomes

    def test_the_summary_says_how_many_mutants_ran_of_how_many(self):
        made, outcomes = self.sampled()

        code, summary = self.report(made, outcomes)

        self.assertEqual(code, 0)
        self.assertIn(f"Ran {len(planned(made))} of 300 mutants: a sample", summary)

    def test_the_summary_of_a_sample_gives_the_weighted_total(self):
        made, outcomes = self.sampled()

        self.assertIn("**100%** (before mutants-equivalent.txt)", self.report(made, outcomes)[1])

    def test_the_gate_verdict_is_read_from_its_json_report(self):
        report = {"checks": [{"name": "cargo-mutants", "status": "FAILED", "summary": "Packages below their minimum: p 1% (minimum 75%)."}]}

        self.assertEqual(mutants.verdict(json.dumps(report)), "**FAILED** Packages below their minimum: p 1% (minimum 75%).")
        self.assertIn("error: no such package", mutants.verdict("error: no such package\n"))

    def test_a_lost_shard_fails_and_gives_no_score(self):
        made, outcomes = self.sampled()

        code, summary = self.report(made, outcomes[:-1])

        self.assertEqual(code, 1)
        self.assertIn("INCOMPLETE, there is no score", summary)
        self.assertNotIn("Total, weighted", summary)

    def test_a_shard_stopped_at_its_deadline_fails(self):
        made, outcomes = self.sampled()
        outcomes[0] = outcomes[0][:-1]

        self.assertEqual(self.report(made, outcomes)[0], 1)

    def test_a_single_shard_is_found_where_download_artifact_puts_it(self):
        made = mutants.make_plan(change(ward_lang_node=2))
        made["scope"] = {"head": "a" * 40, "base": "b" * 40, "since": "the last push", "rust_files": 1}
        ran = [outcome(m["name"], m["package"], "MissedMutant") for m in planned(made)]

        code, summary = self.report(made, [ran], nested=False)

        self.assertEqual(code, 0)
        self.assertIn("Ran 2 of 2 mutants: the whole change", summary)

    def test_a_lost_shard_of_a_whole_workspace_run_fails(self):
        made = {"mode": "full", "totals": {}, "shards": [], "scope": {"event": "workflow_dispatch"}}

        code, summary = self.report(made, [[outcome("a", "p", "CaughtMutant")]] * 47)

        self.assertEqual(code, 1)
        self.assertIn("47 of the 48 shards", summary)

    def test_a_change_without_rust_code_says_that_no_mutant_ran(self):
        made = {"mode": "none", "totals": {}, "shards": [], "scope": {"head": "a" * 40, "base": "b" * 40, "since": "the last push", "rust_files": 0}}

        code, summary = self.report(made, [])

        self.assertEqual(code, 0)
        self.assertIn("**No mutant ran:** no Rust code changed since the last push.", summary)

    def test_a_change_of_test_code_only_says_that_no_mutant_ran(self):
        made = {"mode": "none", "totals": {}, "shards": [], "scope": {"head": "a" * 40, "base": "b" * 40, "since": "the last push", "rust_files": 2}}

        summary = self.report(made, [])[1]

        self.assertIn("**No mutant ran:** the 2 changed Rust files hold no mutant (test code", summary)

    def test_collect_keeps_the_name_package_result_and_seconds_of_each_mutant(self):
        baseline = {"scenario": "Baseline", "summary": "Success"}
        ran = outcome("a", "p", "CaughtMutant") | {"phase_results": [{"duration": 10.4}, {"duration": 2.2}]}
        (self.root / "in.json").write_text(json.dumps({"outcomes": [baseline, ran]}))

        with contextlib.redirect_stdout(io.StringIO()):
            mutants.main(["collect", "--outcomes", str(self.root / "in.json"), "--out", str(self.root / "counts" / "outcomes.json")])

        kept = json.loads((self.root / "counts" / "outcomes.json").read_text())["outcomes"]
        self.assertEqual(kept, [outcome("a", "p", "CaughtMutant") | {"seconds": 13}])


class ScopeTest(unittest.TestCase):
    """The commits to mutate, in a repository made for each test."""

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        previous = os.getcwd()
        os.chdir(self.directory.name)
        self.addCleanup(os.chdir, previous)
        identity = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.com", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.com",
                    "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        environment = mock.patch.dict(os.environ, identity)
        environment.start()
        self.addCleanup(environment.stop)
        self.git("init", "-q", "-b", "main")
        self.released = self.commit("src.rs", "one")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")

    def git(self, *args):
        return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout.strip()

    def commit(self, name, text):
        Path(name).write_text(text)
        self.git("add", name)
        self.git("commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")

    def branch(self, name, *files):
        self.git("checkout", "-q", "-b", name, "main")
        commits = [self.commit(file, file) for file in files]
        self.git("update-ref", f"refs/remotes/origin/{name}", "HEAD")
        self.git("checkout", "-q", "main")
        return commits

    def test_the_release_branch_is_the_highest_version_without_a_tag(self):
        self.assertEqual(mutants.release_branch(["main", "0.9.0", "0.14.2", "0.14.10"], {"v0.9.0"}), "0.14.10")
        self.assertIsNone(mutants.release_branch(["main", "0.13.0", "0.14.1"], {"v0.14.1"}))
        self.assertIsNone(mutants.release_branch(["main"], set()))

    def test_the_first_nightly_run_takes_what_the_release_branch_added_to_main(self):
        commits = self.branch("0.2.0", "a.rs", "b.rs")

        found = mutants.nightly_scope({})

        self.assertEqual((found["base"], found["head"], found["branch"]), (self.released, commits[-1], "0.2.0"))

    def test_a_later_nightly_run_starts_where_the_last_one_ended(self):
        commits = self.branch("0.2.0", "a.rs", "b.rs")

        found = mutants.nightly_scope({"branch": "0.2.0", "sha": commits[0]})

        self.assertEqual((found["base"], found["since"]), (commits[0], "the last nightly run"))

    def test_the_point_of_another_branch_or_of_a_rewritten_one_is_not_used(self):
        self.branch("0.2.0", "a.rs")
        elsewhere = self.branch("other", "c.rs")[0]

        for point in ({"branch": "0.1.0", "sha": elsewhere}, {"branch": "0.2.0", "sha": elsewhere}, {"branch": "0.2.0", "sha": "0" * 40}):
            self.assertEqual(mutants.nightly_scope(point)["base"], self.released, point)

    def test_without_a_release_branch_the_nightly_run_has_nothing_to_do(self):
        self.assertEqual(mutants.nightly_scope({})["reason"], "no release branch is being prepared")

    def test_a_push_mutates_what_it_adds(self):
        head = self.commit("b.rs", "two")

        found = mutants.change_scope("push", "", self.released)

        self.assertEqual((found["base"], found["head"]), (self.released, head))

    def test_a_pull_request_into_main_takes_only_its_last_push_and_writes_no_diff_without_rust(self):
        self.git("checkout", "-q", "-b", "work")
        self.commit("code.rs", "code")
        before = self.git("rev-parse", "HEAD")
        head = self.commit("notes.md", "notes")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--no-ff", "-m", "merge", "work")

        with contextlib.redirect_stdout(io.StringIO()):
            mutants.main(["scope", "--event", "pull_request", "--base-ref", "main", "--before", before, "--out", "plan"])

        scoped = json.loads(Path("plan/scope.json").read_text())
        self.assertEqual((scoped["base"], scoped["head"], scoped["rust_files"]), (before, head, 0))
        self.assertEqual(Path("plan/change.diff").read_bytes(), b"")


class WorkflowTest(unittest.TestCase):
    def jobs(self):
        body = WORKFLOW.split("\njobs:\n", 1)[1]
        parts = re.split(r"(?m)^  ([a-z][a-z-]*):\n", body)
        return dict(zip(parts[1::2], parts[2::2]))

    def test_the_limit_and_the_deadline_are_those_of_the_plan(self):
        shard = self.jobs()["mutants-shard"]

        self.assertIn(f"|| {mutants.LIMIT_MINUTES} }}}}", shard)
        self.assertIn(f"{mutants.DEADLINE_SECONDS // 60}m)", shard)
        self.assertLess(mutants.PLANNED_SECONDS, mutants.DEADLINE_SECONDS)
        self.assertLess(mutants.DEADLINE_SECONDS, mutants.LIMIT_MINUTES * 60)

    def test_the_nightly_run_starts_no_other_job(self):
        jobs = self.jobs()
        for name, job in jobs.items():
            if name.startswith("mutants"):
                continue
            condition = re.search(r"(?m)^    if: (.*)$", job)
            self.assertIsNotNone(condition, f"{name} runs on a schedule")
            never_on_schedule = ["github.event_name != 'schedule'", "github.event_name == 'pull_request'", "needs.corpus-plan.result == 'success'"]
            self.assertTrue(any(text in condition[1] for text in never_on_schedule), f"{name}: {condition[1]}")

    def test_the_workflow_takes_the_scope_from_the_event_and_not_from_a_fixed_revision(self):
        self.assertIn("mutants.py\" scope ", WORKFLOW)
        self.assertNotRegex(WORKFLOW, r"--base(?![-\w])")


if __name__ == "__main__":
    unittest.main()
