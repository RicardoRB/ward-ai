#!/usr/bin/env python3
"""Peak memory of a small project with and without one file over the analysis work limit (#1299).

    dense_file_memory.py --ward <ward> [--runs 3] [--languages a,b] [--rules one|strict] [--limit 20]

For each language it writes five small files into a temporary folder and runs `ward check` on them with
an empty cache, then again with one more file of about 1 MB in each of three shapes. It prints a markdown
table of the medians and exits 1 when a shape costs more than the limit over the small project, or when
`ward` crashes on it. openapi and android are left out: their documents cannot reach the work limit.
Unix only.

On Linux the memory allocator may take huge pages of 2 MB, which moves the peak of a small project by 10 to 20 MB from
one build to the next. Set MIMALLOC_ALLOW_THP=0 to compare builds without them.
"""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

LANGUAGES = ("java", "kotlin", "python", "typescript", "javascript", "csharp", "rust", "swift")
SHAPES = ("flat", "declaration", "chain")
SHAPE_TITLES = {
  "flat": "Flat statements",
  "declaration": "One huge declaration",
  "chain": "One operator chain"
}
DENSE_BYTES = 1_000_000
SMALL_FILES = 5
SMALL_UNITS = 20
LIMIT_PERCENT = 20
# The rule of `--rules one` where a language has no file-length rule.
ONE_RULE = {"python": "print-empty-string"}

# (extension, one unit of a small file); `#` is the number of the unit.
SMALL = {
  "java": ("java", "class S# { int f(int a) { return a + #; } }\n"),
  "kotlin": ("kt", "class S# { fun f(a: Int): Int { return a + # } }\n"),
  "python": ("py", "def f#(a):\n    return a + #\n"),
  "typescript": ("ts", "export function f#(a: number): number { return a + #; }\n"),
  "javascript": ("js", "export function f#(a) { return a + #; }\n"),
  "csharp": ("cs", "class S# { int F(int a) { return a + #; } }\n"),
  "rust": ("rs", "pub fn f#(a: i32) -> i32 { a + # }\n"),
  "swift": ("swift", "struct S# { func f(a: Int) -> Int { return a + # } }\n")
}

# (head, repeated body, tail) of the dense file of each shape.
_SCRIPT = {
  "flat": ("", "f([1, 2]);\n", ""),
  "declaration": ("const x = [\n", "{ a: 1, b: g(2) },\n", "];\n")
}
_SCRIPT_CHAIN = ("const x = 0\n", "+ a[1] * b\n", ";\n")
DENSE = {
  "java": {
    "flat": ("class G { void m() {\n", "f(new int[] {1, 2});\n", "} }\n"),
    "declaration": ("class G { Object x = l(", " g(1, a[2]),\n", "0); }\n"),
    "chain": ("class G { int x = 0\n", "+ a[1] * b\n", ";}\n")
  },
  "kotlin": {
    "flat": ("", "val x# = listOf(1, 2)\n", ""),
    "declaration": ("val x = listOf(\n", "f(1, g(2)),\n", "0)\n"),
    "chain": ("val x = 0 +\n", "a[1] * b +\n", "0\n")
  },
  "python": {
    "flat": ("", "x=[1,2]\n", ""),
    "declaration": ("x = [\n", "f(1, g(2)),\n", "0]\n"),
    "chain": ("x = (0\n", "+ a[1] * b\n", ")\n")
  },
  "typescript": {**_SCRIPT, "chain": _SCRIPT_CHAIN},
  "javascript": {**_SCRIPT, "chain": _SCRIPT_CHAIN},
  "csharp": {
    "flat": ("class G { void M() {\n", "F(new int[] {1, 2});\n", "} }\n"),
    "declaration": ("class G { object x = L(", "G(1, a[2]),\n", "0); }\n"),
    "chain": ("class G { int x = 0\n", "+ a[1] * b\n", ";}\n")
  },
  "rust": {
    "flat": ("fn m() {\n", "f([1, 2]);\n", "}\n"),
    "declaration": ("const X: &[A] = &[\n", "f(1, g(2)),\n", "];\n"),
    "chain": ("const X: i32 = 0\n", "+ a[1] * B\n", ";\n")
  },
  "swift": {
    "flat": ("", "let x# = [1, 2]\n", ""),
    "declaration": ("let x = [\n", "f(1, g(2)),\n", "0]\n"),
    "chain": ("let x = 0\n", "+ a[1] * b\n", "")
  }
}

def numbered(unit, count):
  return "".join(unit.replace("#", str(i)) for i in range(count))

def dense_text(head, body, tail, size):
  """`head`, `body` repeated with its number for `#`, and `tail`, in at most about `size` characters."""
  count = (size - len(head) - len(tail)) // len(body.replace("#", "12345"))
  return head + numbered(body, count) + tail

def rss_mb(maxrss, platform):
  """`ru_maxrss` in MB: it counts bytes on macOS and KB on Linux."""
  return maxrss / (1048576 if platform == "darwin" else 1024)

def median(values):
  return statistics.median(values)

def percent_over(value, base):
  return (value / base - 1) * 100

def reported_as(output):
  """How the JSON of `ward check` reports the dense file: `too-complex`, the status of the check or `crash`."""
  try:
    check = json.loads(output)["checks"][0]
    if [s["reason"] for s in check.get("skippedFiles", [])] == ["too-complex"]:
      return "too-complex"
    return check["status"]
  except (ValueError, KeyError, IndexError, TypeError):
    return "crash"

def over_limit(base_mb, mb, report, limit):
  """A shape fails when `ward` crashes on it or its peak is more than `limit` percent over the base."""
  return report == "crash" or percent_over(mb, base_mb) > limit

def table_header():
  titles = ["Language", "Base"] + [SHAPE_TITLES[s] for s in SHAPES]
  return "| " + " | ".join(titles) + " |\n" + "|---" * len(titles) + "|"

def table_row(language, base, shapes):
  """`base` is (MB, CPU seconds); `shapes` maps each shape to (MB, CPU seconds, report)."""
  cells = [language, f"{base[0]:.1f} MB, {base[1]:.2f} s"]
  for shape in SHAPES:
    mb, cpu, report = shapes[shape]
    cells.append(f"{mb:.1f} MB ({percent_over(mb, base[0]):+.0f} %), {cpu:.2f} s, {report}")
  return "| " + " | ".join(cells) + " |"

def ward_toml(language, rules):
  text = 'version = 2\n[checks.ward]\nenabled = true\nuses = "ward"\nprofiles = ["default"]\n'
  if rules == "one":
    return text + f'rules = ["ward:{language}/{ONE_RULE.get(language, "file-length")}"]\n'
  return text + 'rules-file = "ward-rules.toml"\n'

def write_project(root, language, rules):
  """Writes the small project and returns the path where the dense file goes."""
  extension, unit = SMALL[language]
  source = root / "src"
  source.mkdir(parents=True)
  (root / "ward.toml").write_text(ward_toml(language, rules))
  if rules == "strict":
    (root / "ward-rules.toml").write_text(
      f'version = 1\n[select]\npreset = "strict"\nlanguages = ["{language}"]\n'
    )
  for i in range(SMALL_FILES):
    (source / f"S{i}.{extension}").write_text(numbered(unit, SMALL_UNITS))
  return source / f"Dense.{extension}"

def run_once(ward, root):
  """(peak MB, user CPU seconds, report) of one `ward check` with an empty cache."""
  shutil.rmtree(root / ".ward", ignore_errors=True)
  env = {k: v for k, v in os.environ.items() if not k.startswith("WARD_")}
  process = subprocess.Popen(
    [ward, "check", "--gate", "ward", "--format", "json", "--max-findings=1"],
    cwd=root,
    env=env,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL
  )
  output = process.stdout.read()
  process.stdout.close()
  # wait4 gives the usage of this child alone; getrusage would keep the peak of the largest child so far.
  _, status, usage = os.wait4(process.pid, 0)
  process.returncode = os.waitstatus_to_exitcode(status)
  report = "crash" if process.returncode < 0 else reported_as(output)
  return rss_mb(usage.ru_maxrss, sys.platform), usage.ru_utime, report

def measure(ward, root, runs):
  """The median peak and CPU of `runs` runs; a crash in any of them is the report."""
  results = [run_once(ward, root) for _ in range(runs)]
  reports = [r[2] for r in results]
  report = "crash" if "crash" in reports else reports[0]
  return median([r[0] for r in results]), median([r[1] for r in results]), report

def measure_language(ward, root, language, runs, rules):
  """(base, {shape: result}) of one language."""
  dense = write_project(root, language, rules)
  base = measure(ward, root, runs)
  if base[2] == "crash":
    sys.exit(f"{language}: ward crashed on the small project")
  shapes = {}
  for shape in SHAPES:
    dense.write_text(dense_text(*DENSE[language][shape], DENSE_BYTES))
    shapes[shape] = measure(ward, root, runs)
    dense.unlink()
  return base, shapes

def language_list(text):
  names = text.split(",")
  unknown = [n for n in names if n not in LANGUAGES]
  if unknown:
    raise argparse.ArgumentTypeError(f"unknown language: {', '.join(unknown)}")
  return names

def positive(text):
  value = int(text)
  if value < 1:
    raise argparse.ArgumentTypeError("must be at least 1")
  return value

def parse_args(argv):
  parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
  parser.add_argument("--ward", required=True, help="the ward binary to measure")
  parser.add_argument(
    "--runs",
    type=positive,
    default=3,
    help="runs of each measure; the median counts"
  )
  parser.add_argument(
    "--languages",
    type=language_list,
    default=list(LANGUAGES),
    help="comma-separated"
  )
  parser.add_argument(
    "--rules",
    choices=("one", "strict"),
    default="strict",
    help="one cheap rule or the strict preset"
  )
  parser.add_argument(
    "--limit",
    type=float,
    default=LIMIT_PERCENT,
    help="percent over the base that fails"
  )
  return parser.parse_args(argv)

def main(argv):
  args = parse_args(argv)
  ward = Path(args.ward).resolve()
  if not ward.is_file():
    sys.exit(f"no such file: {ward}")
  failed = False
  print(table_header(), flush=True)
  with tempfile.TemporaryDirectory() as temporary:
    for language in args.languages:
      base, shapes = measure_language(
        str(ward),
        Path(temporary) / language,
        language,
        args.runs,
        args.rules
      )
      print(table_row(language, base[:2], shapes), flush=True)
      failed |= any(
        over_limit(base[0], mb, report, args.limit) for mb,
        _,
        report in shapes.values()
      )
  return 1 if failed else 0

if __name__ == "__main__":
  sys.exit(main(sys.argv[1:]))
