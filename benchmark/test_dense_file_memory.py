"""Offline tests of benchmark/dense_file_memory.py: `python3 -m unittest discover -s benchmark`."""
import contextlib
import io
import unittest

import dense_file_memory as d

class DenseFileMemoryTest(unittest.TestCase):
  def test_a_dense_text_numbers_its_units_and_stays_within_the_size(self):
    text = d.dense_text("[\n", "x# = 1\n", "]\n", 1000)
    self.assertTrue(text.startswith("[\nx0 = 1\nx1 = 1\n"))
    self.assertTrue(text.endswith("]\n"))
    self.assertLessEqual(len(text), 1000)
    self.assertGreater(len(text), 500)

  def test_every_language_has_a_small_file_and_every_shape_near_the_size(self):
    for language in d.LANGUAGES:
      self.assertIn(language, d.SMALL)
      self.assertEqual(sorted(d.DENSE[language]), sorted(d.SHAPES))
      for shape in d.SHAPES:
        size = len(d.dense_text(*d.DENSE[language][shape], d.DENSE_BYTES))
        self.assertTrue(d.DENSE_BYTES // 2 < size <= d.DENSE_BYTES, f"{language} {shape} {size}")

  def test_maxrss_is_in_kb_on_linux_and_in_bytes_on_macos(self):
    self.assertEqual(d.rss_mb(512000, "linux"), 500.0)
    self.assertEqual(d.rss_mb(524288000, "darwin"), 500.0)

  def test_the_median_ignores_an_outlier(self):
    self.assertEqual(d.median([3.0, 99.0, 2.0]), 3.0)

  def test_percent_over_the_base(self):
    self.assertAlmostEqual(d.percent_over(150, 100), 50)
    self.assertAlmostEqual(d.percent_over(90, 100), -10)

  def test_only_a_peak_past_the_limit_or_a_crash_fails(self):
    self.assertFalse(d.over_limit(100, 120, "too-complex", 20))
    self.assertTrue(d.over_limit(100, 121, "too-complex", 20))
    self.assertTrue(d.over_limit(100, 100, "crash", 20))

  def test_reads_how_the_file_was_reported(self):
    skipped = '{"checks": [{"status": "passed", "skippedFiles": [{"reason": "too-complex"}]}]}'
    self.assertEqual(d.reported_as(skipped), "too-complex")
    self.assertEqual(d.reported_as('{"checks": [{"status": "failed"}]}'), "failed")
    self.assertEqual(d.reported_as(""), "crash")
    self.assertEqual(d.reported_as('{"checks": []}'), "crash")

  def test_a_table_row_has_the_base_and_one_cell_per_shape(self):
    shapes = {shape: (150.0, 0.5, "too-complex") for shape in d.SHAPES}
    row = d.table_row("java", (100.0, 0.25), shapes)
    self.assertEqual(row.count("|"), d.table_header().splitlines()[0].count("|"))
    self.assertTrue(
      row.startswith("| java | 100.0 MB, 0.25 s | 150.0 MB (+50 %), 0.50 s, too-complex |")
    )

  def test_one_rule_is_file_length_except_for_python(self):
    self.assertIn('rules = ["ward:java/file-length"]', d.ward_toml("java", "one"))
    self.assertIn('rules = ["ward:python/print-empty-string"]', d.ward_toml("python", "one"))
    self.assertIn('rules-file = "ward-rules.toml"', d.ward_toml("java", "strict"))

  def test_an_unknown_language_is_refused(self):
    with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
      d.parse_args(["--ward", "ward", "--languages", "openapi"])

if __name__ == "__main__":
  unittest.main()
