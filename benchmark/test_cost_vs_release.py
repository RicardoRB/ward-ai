"""Offline tests of benchmark/cost_vs_release.py: `python3 -m unittest discover -s benchmark`."""
import unittest

import cost_vs_release as c

GNU = """\tCommand being timed: "ward check"
\tUser time (seconds): 1.50
\tSystem time (seconds): 0.20
\tElapsed (wall clock) time (h:mm:ss or m:ss): 1:02.50
\tMaximum resident set size (kbytes): 512000
\tCommand being timed: "ward check"
\tUser time (seconds): 2.00
\tElapsed (wall clock) time (h:mm:ss or m:ss): 0:03.25
\tMaximum resident set size (kbytes): 1024000
"""
BSD = """        2.50 real         1.25 user         0.10 sys
           524288000  maximum resident set size
                 1234  page reclaims
"""


class CostTest(unittest.TestCase):
    def test_reads_gnu_time_runs(self):
        self.assertEqual(c.parse_time(GNU), [(1.5, 62.5, 500.0), (2.0, 3.25, 1000.0)])

    def test_reads_bsd_time_runs(self):
        self.assertEqual(c.parse_time(BSD), [(1.25, 2.5, 500.0)])

    def test_a_run_without_a_peak_is_dropped(self):
        self.assertEqual(c.parse_time("\tCommand being timed: x\n\tUser time (seconds): 1\n"), [])

    def test_within_the_allowance_passes_and_beyond_fails(self):
        old = [(10.0, 5.0, 1000.0)] * 3
        ok = [(10.0 * 1.1 + c.ALLOWANCE_CPU_S, 5.0, 1000.0 * 1.1 + c.ALLOWANCE_RSS_MB)] * 3
        self.assertEqual(c.check(old, ok), [])
        over = [(11.0 + c.ALLOWANCE_CPU_S + 0.1, 5.0, 1100.0 + c.ALLOWANCE_RSS_MB + 1)] * 3
        failures = c.check(old, over)
        self.assertEqual(len(failures), 2)
        self.assertIn("user CPU", failures[0])
        self.assertIn("peak memory", failures[1])

    def test_the_median_decides_not_one_outlier(self):
        old = [(10.0, 1.0, 100.0)] * 3
        new = [(10.0, 1.0, 100.0), (10.0, 1.0, 100.0), (99.0, 1.0, 100.0)]
        self.assertEqual(c.check(old, new), [])

    def test_clippy_adds_cpu_and_keeps_the_larger_peak(self):
        self.assertEqual(c.with_clippy([(1.0, 2.0, 300.0)], [(4.0, 5.0, 900.0)]), [(5.0, 7.0, 900.0)])

    def test_the_table_has_a_row_per_binary_and_names_a_failed_scenario(self):
        run = lambda u, r: [(u, u, r)] * 3
        markdown, failures = c.report({"crates-cold": {"old": run(10, 100), "new": run(40, 100), "clippy": run(5, 500)}})
        self.assertEqual(sum(1 for line in markdown.splitlines() if line.startswith("| crates-cold")), 3)
        self.assertIn("0.13.1 + clippy", markdown)
        self.assertEqual(len(failures), 1)
        self.assertIn("crates-cold: user CPU", markdown)

    def test_a_scenario_missing_a_binary_fails(self):
        _, failures = c.report({"x": {"old": [(1.0, 1.0, 1.0)]}})
        self.assertEqual(failures, ["x: no runs of both binaries"])


if __name__ == "__main__":
    unittest.main()
