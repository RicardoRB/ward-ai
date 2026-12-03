# Tree-sitter spike (Rust migration, 0.13.0)

One week, Python and Java. Go if all three hold, otherwise rule kinds get rewritten instead:

1. The tree dump of every syntax fixture equals the Java one, or a short list of differences each with a reason.
2. Every `forbidden-node` fixture (`expected.txt`) of both languages passes with a minimal Rust `forbidden-node`.
3. Parsing the Java and Python corpora is at least 3× faster than a cold JVM.

## Tools

- `ward-frontend-antlr/.../SpikeTreeDumpTest.java` writes the golden: the `SyntaxNode` tree rules see,
  one node per line (`kind line:column-line:column`, 1-based, UTF-16 columns, end inclusive).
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
