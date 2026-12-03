# Tree-sitter spike (Rust migration, 0.13.0)

One week, Python and Java. Go if all three hold, otherwise rule kinds get rewritten instead:

1. The tree dump of every syntax fixture equals the Java one, or a short list of differences each with a reason.
2. Every `forbidden-node` fixture (`expected.txt`) of both languages passes with a minimal Rust `forbidden-node`.
3. Parsing the Java and Python corpora is at least 3× faster than a cold JVM.

## Tools

- `ward-frontend-antlr/.../SpikeTreeDumpTest.java` writes the golden: the `SyntaxNode` tree rules see,
  one node per line (`kind line:column-line:column`, 1-based, end inclusive). Columns count code
  points, not UTF-16 units: ANTLR's `CodePointCharStream` makes an emoji one column.
- `crates/ward-spike-trees` writes the same format from tree-sitter (`dump`) and compares two dumps (`diff`).

```bash
S=$PWD/ward-frontend-antlr/src/test/resources/syntax
./mvnw -q -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false -Dtest=SpikeTreeDumpTest "-Dward.spike.dump.in=$S/python:$S/java" "-Dward.spike.dump.out=$PWD/spike/golden" test
cargo build --release --manifest-path crates/ward-spike-trees/Cargo.toml
crates/ward-spike-trees/target/release/ward-spike-trees dump spike/ours $S/python $S/java
crates/ward-spike-trees/target/release/ward-spike-trees diff spike/golden spike/ours
```

For the corpora, pass the extracted Healthchecks, CTFd, Commons Lang and PetClinic folders as extra
`dump.in` folders (see `ward-cli/src/test/resources/corpus/archives.txt` and `fetch-corpora.sh`).

## Baseline (2026-12-03, community grammars, no aliasing)

tree-sitter 0.27.2, tree-sitter-python 0.25.0, tree-sitter-java 0.23.5, 29 syntax fixtures (18 Python, 11 Java):

- files identical: 0/29
- golden nodes matched: 1,162/5,245 (22.2 %), almost all of them punctuation and keywords
- parse: 5 ms against 629 ms inside the JVM test (not a fair benchmark yet: tiny files, includes ANTLR warm-up)

## Finding that changes the plan

The golden tree keeps every ANTLR rule level. A Python name in an expression is
`test > or_test > and_test > not_test > comparison > expr > atom_expr > atom > name > NAME`, ten nodes;
tree-sitter-python gives one `identifier`. Java has the same with `expression > primary` and
`typeType > classOrInterfaceType > classType > typeIdentifier`. An `alias` renames a node but cannot
create the missing levels, so "community grammar + alias" alone cannot produce an identical dump.
Rules name these levels (`expression` 204 times, `atom_expr` 97, `expr_stmt` 39 in the rule TOMLs).

Options for the week, to measure on Python first:

- **A. Shape pass.** Keep the community grammar and add a Rust pass per language that rebuilds the
  ANTLR levels from the tree-sitter tree (wrap a leaf in its precedence chain, split `assignment` into
  `expr_stmt` + `testlist_star_expr`, and so on). Grammar stays upstream; the pass is the contract.
- **B. Transliterated grammar.** Write `grammar.js` from `Python3Parser.g4` and `JavaParser.g4`, rule
  for rule, with the chain rules visible. Same shape by construction; we own two grammars and lose
  upstream fixes.

Measure for each: matched nodes after one day, kinds still missing, and parse time on the corpora.

## Python result (2026-12-03, option A)

`crates/ward-spike-trees/src/python.rs` is the shape pass: about 1,400 lines that rebuild every
`Python3Parser.g4` level from the tree-sitter-python 0.25.0 tree and emulate the NEWLINE, INDENT,
DEDENT and EOF tokens of `Python3LexerBase` from the gaps between the real tokens.

| Set | Files identical | Golden nodes matched |
|---|---|---|
| 18 Python syntax fixtures | 18/18 | 2,759/2,759 |
| Healthchecks 5.0.3, CTFd 3.8.9, FastAPI template 0.12.0 (1,037 files) | 1,037/1,037 | 2,531,882/2,531,882 |

There are no remaining differences. Parse time over the 1,037 corpus files:

| | Time |
|---|---|
| JVM, `SpikeTreeDumpTest`, cold | 113,518 ms (parse only) |
| Rust, tree-sitter parse | 321 ms |
| Rust, shape pass | 449 ms |
| Rust, whole `dump` including file I/O and writing the trees | 4.4 s wall, 15.7 MB peak RSS |

The machine had a load of about 30 on 10 cores during both runs, so the numbers are rough. Parse plus
shape takes 0.8 s, about 140× the cold JVM, far beyond the 3× of criterion 3. The JVM figure includes
ANTLR's cold adaptive prediction, which is what a `ward check` run pays.

What the pass had to reproduce, besides adding the chain levels:

- Lexer: NEWLINE spans only the last char of its match, and it is skipped inside brackets and before
  blank or comment lines. A DEDENT takes the line of the last real token and has width 1. At EOF with
  open indents the lexer emits NEWLINE, DEDENTs and an `<EOF>` token of width 5. `...` in a relative
  import is one token, and the soft keywords `match`, `case`, `type` and `_` become keyword tokens
  inside `name`.
- Parser: chains of `or`/`and`, comparisons and unary operators flatten into one node. `not in` and
  `is not` are two tokens. `case _` is a `capture_pattern`.
- Spans: the `SyntaxSpans` rules for an empty rule and for an EOF stop token on column 0, and columns
  in code points.
- tree-sitter: `*f(x)` comes out as a call of `*f`, so the pass rebuilds `star_expr` around the call.
  `from __future__ import` makes `__future__` a keyword leaf, so the pass rebuilds `dotted_name > name > NAME`.

Not yet measured: criterion 2 (`forbidden-node` fixtures), Java (option A not started, raw tree only),
and the error-recovery trees of files that do not parse (the corpora and fixtures all parse).
