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
cargo run --release -- /tmp/regex-dump.jsonl                # report and exit code
WARD_REGEX_DUMP=/tmp/regex-dump.jsonl cargo test            # the same, as a test
```

## Result (0.12.4 tree, after the rewrites)

| | count |
|---|---|
| TOML files read | 209 |
| Semgrep-derived files skipped by name | 0 |
| Regex fields found | 1901 (1 is not a Java regex and is ignored) |
| Patterns compared | 1900 |
| Compiled by fancy-regex | 1900 (7 did not before the rewrites) |
| Texts compared (pattern x text) | 132,776 |
| Mismatches | 0 (62 patterns before the rewrites) |
| Rules rewritten in the TOML | 69 |

## What was rewritten

- `$` (Java: end of input or before a final line terminator; Rust: end of input only) became
  `(?=(?:\r\n|[\n\r\x{85}\x{2028}\x{2029}])?\z)`, which is what Java's `$` means without `(?m)`.
  60 rules whose patterns saw a text that ends in a newline (Python statement nodes, secret lines).
- Variable-length look-behind, which fancy-regex rejects, became alternations of constant-size
  look-behinds (`swift/hard-coded-credential`, `csharp/untrusted-deserialization`) or a
  lookbehind-free equivalent (`python/true-false-comparison`, `python/simplify-boolean-expression`).
  Each was checked against the old pattern on 300,000 to 400,000 random strings.
- `\p{Alnum}` (Java only) became `[A-Za-z0-9]`; `[\w-]{50,1000}` and `[\w-]{138,300}` became
  `[A-Za-z0-9_-]{...}`, which is what Java's ASCII `\w` matches and builds a small automaton.

## Not covered

- The comparison only sees fixture texts. Two classes of difference stay possible on other input:
  `\w`, `\d`, `\s`, `\b` are ASCII in Java and Unicode in Rust (940 of the 1896 rule/pattern pairs
  use one), and `.` skips `\r`, `\x{85}`, `\x{2028}` and `\x{2029}` in Java but only `\n` in Rust.
- 815 patterns still hold a bare `$`; none of them sees a text ending in a newline on its fixtures.
