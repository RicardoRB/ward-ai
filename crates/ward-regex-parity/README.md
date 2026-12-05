# ward-regex-parity

Checks that every regex of the rule TOMLs finds the same matches in `fancy-regex` 0.16 as in
`java.util.regex` (#1038, epic #1060).

## How it works

1. `RegexParityDumpTest` (Java, `ward-cli`) walks every rule TOML under
   `ward-*/src/main/resources/rules/` and collects each regex field (keys such as `text`,
   `pattern`, `regex`, `regexes`, `*-text`, `*-pattern`, `*-format`, `call`, `types`, ...) of the
   rule table and of its embedded `body`. For each pattern it collects the texts the pattern can
   see on the rule's fixtures: the text of every syntax node (leaves joined without separator and
   joined by a space), every line, and for secret rules every line with its newline and the whole
   file. It writes `rule`, `key`, `pattern` and, per text, the `find()` spans (code point indices)
   and the `matches()` result to a JSON-lines file. Files whose name contains `semgrep` are counted
   and never opened.
2. This crate replays the dump with `fancy-regex` and reports patterns that do not compile and
   texts whose first match, non-empty matches or full match differ. The empty match that Java
   reports right after a match is not compared.

```bash
./mvnw -pl ward-cli -am -Dtest=RegexParityDumpTest -Dward.regex.dump=/tmp/regex-dump.jsonl \
  -Dsurefire.failIfNoSpecifiedTests=false -Djacoco.skip=true test
cargo run --release < /tmp/regex-dump.jsonl                 # report and exit code
cp /tmp/regex-dump.jsonl "$TMPDIR/ward-regex-dump.jsonl" && cargo test   # the same, as a test (skipped without that file)
```

## Java compatibility layer

`java_compat(pattern)` (`src/java_compat.rs`) translates a Java pattern into a fancy-regex pattern
with Java semantics, token by token (escapes, character classes with nesting, groups with the
`(?s)` flag, `\Q..\E`). The replay applies it before compiling; the rule engine (#1042) will move it
into the engine. It covers:

- `$` and `\Z`: the end, or just before a final line terminator (`\n`, `\r\n`, `\r`, `\x{85}`,
  `\x{2028}`, `\x{2029}`).
- `.` without `(?s)`: does not match any of those terminators.
- `\w \W \d \D \s \S`: ASCII, also inside character classes (negations become a nested class).
- `\b \B`: ASCII, as two look-arounds because fancy-regex rejects `(?-u:\b)`. Patterns that use
  `\b` therefore run in the backtracking VM instead of the regex crate: measure before the engine
  relies on them for large inputs.
- `\Q..\E`: escaped literally.

## Text sets

`RegexParityDumpTest` writes every text five times, so Java's matches are the reference:
set 0 the fixture text, set 1 with `\n` appended, set 2 with a non-ASCII letter (`\u00e9`), set 3
with a non-ASCII digit (`\u0663`) and set 4 with a `\r` inserted, in the middle of the text.

## Result

| | count |
|---|---|
| TOML files read | 209 |
| Semgrep-derived files skipped by name | 0 |
| Regex fields found | 1901 (1 is not a Java regex and is ignored) |
| Patterns compared | 1900 |
| Compiled by fancy-regex | 1900 (7 did not before the rewrites) |
| Texts compared (pattern x text, 5 sets) | 663,880 |
| Mismatches per set (0..4) | 0, 0, 0, 0, 0 |
| Rules rewritten in the TOML | 6 |

## What was rewritten in the TOML

- Variable-length look-behind, which fancy-regex rejects, became alternations of constant-size
  look-behinds (`swift/hard-coded-credential`, `csharp/untrusted-deserialization`) or a
  lookbehind-free equivalent (`python/true-false-comparison`,
  `python/simplify-boolean-expression`). Each was checked against the old pattern on 300,000 to
  400,000 random strings.
- `\p{Alnum}` (Java only) became `[A-Za-z0-9]` (`secrets/airtable-personnal-access-token`).
- `[\w-]{50,1000}` and `[\w-]{138,300}` became `[A-Za-z0-9_-]{...}`: Rust's Unicode `\w` builds an
  automaton over the size limit (`secrets/pypi-upload-token`, `secrets/vault-batch-token`).

## Not covered

- Only fixture texts and their three variants are compared. Other input can still differ where
  the compatibility layer does not reach.
- `(?i)`: Java folds ASCII only; Rust folds Unicode (for example `\x{212A}` matches `k`).
- Java flags other than `s` (such as `(?m)`, `(?x)`, `(?u)`) pass through untranslated; no rule
  pattern uses `(?m)` today.
