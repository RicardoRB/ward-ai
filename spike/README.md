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

After criterion 2 (below), the pass also handles `class_pattern`, literal patterns and the Python 2
`print >> f, x`, which the fixtures of three rules need. Nothing regressed: 18/18 and 1,037/1,037 again.

## Java result (2026-12-04, option A)

`crates/ward-spike-trees/src/java.rs` is the shape pass for tree-sitter-java 0.23.5: about 2,100 lines
that rebuild every `JavaParser.g4` level and place comments as `SyntaxTreeMapper.commentsBefore`
places them. Java uses no `ChildRewriter`, and `SkippedSections` applies only to C#. From
`JavaSession`, only `compilationunit` matters: `compactCompilationUnit` is used only when the unit has
diagnostics.

| Set | Files identical | Golden nodes matched |
|---|---|---|
| 11 Java syntax fixtures | 11/11 | 2,486/2,486 |
| Commons Lang 3.22.0, Spring PetClinic (688 files) | 688/688 | 2,843,842/2,843,842 |

There are no remaining differences. All 29 syntax fixtures of both languages are identical.

| 688 corpus files | Time |
|---|---|
| JVM, `SpikeTreeDumpTest`, cold | 47,773 ms (parse only) |
| Rust, tree-sitter parse | 508 ms |
| Rust, shape pass | 808 ms |

The load was about 100 on 10 cores during the JVM run. A second Rust run under load took 772 + 1,604 ms.
Parse plus shape is about 36× faster than the cold JVM.

What the pass had to reproduce, besides the chain levels (`expression > primary`, `typeType >
classOrInterfaceType > classType`, and so on):

- Lexer: contextual words (`module`, `open`, `requires`, `exports`, `opens`, `to`, `uses`,
  `provides`, `when`, `with`, `transitive`, `yield`, `sealed`, `permits`, `record`, `var`) are keyword
  tokens inside `identifier`, and `typeIdentifier` excludes `var`, `yield`, `record`, `permits` and
  `when`. Shifts are separate tokens (`>>` is `'>' '>'`). `@interface` is two tokens. `null` shows as
  `'null'`, `true` and `false` as `BOOL_LITERAL`.
- Comments: one global cursor; before each child, the hidden comments whose token index is before
  the child's first token. For an empty rule that is the next token. A multi-line comment ends at the
  UTF-16 length after its last newline.
- ANTLR behaviour that the grammar alone does not show:
  - The package part of `classType` is greedy and ends at the first segment with type arguments or
    annotations.
  - In `x instanceof Type name` with a class type and no `final`, `classType` swallows `name` as an
    extra `typeIdentifier`. The corpus has it (`instanceof EnumerablePropertySource enumerable`).
  - Interface methods take the greedy `modifier*` first, then `interfaceMethodModifier` from `default` on.
  - A `switch` statement keeps the old form unless it has an arrow rule, a guard, a comma-separated
    label, a record pattern, or trailing labels with no statements. Otherwise it is
    `switchExpression ';'?`, which takes a following empty statement.
  - `formalParameters` holds the first parameter, then `,` and a `formalParameterList` with the rest.
  - `obj.super()` is `expression '.' methodCall`. `Named.super::m` is a `'super'` token.
- tree-sitter gaps:
  - tree-sitter puts each switch label with no statements in its own group. The pass merges these
    groups into the next one.
  - `import module` (JEP 511) and `super(x)` after other statements (JEP 513) come out as `ERROR`
    nodes in 0.23.5. The pass rebuilds both.
  - A NUL byte stops tree-sitter's lexer. The tool parses a copy where `\0` is U+0001; offsets do not change.

## Criterion 2: forbidden-node fixtures (2026-12-04)

`crates/ward-spike-trees/src/forbidden.rs` is a minimal Rust `forbidden-node` over the rebuilt
tree, about 600 lines. It covers kinds, text regexes (fancy-regex 0.16, with Java's `\w`, `\d` and
`\s` rewritten to ASCII classes), keyword starts, `scope-text` with `%name%`, `follows` paths,
parent and ancestor filters, and modifiers through the `java.toml` modifier table.
`ward-spike-trees forbidden .` runs every rule whose body is `check = "forbidden-node"`, on every
`violating*`/`passing*` pair of its fixture folder, and compares the sorted positions with
`expected*.txt`. It skips the `semgrep-*` rule files (clean-room rule).

| Language | Rules | Pass | Fail |
|---|---|---|---|
| Java | 445 | 445 | 0 |
| Python | 240 | 239 | 1 |

The one failure is in the regex engine, not the tree: `ward:python/true-false-comparison` uses a
variable-length look-behind (`(?<![A-Z]\w{0,60}\.\w{1,60}\s{0,3})`). `java.util.regex` accepts
bounded look-behinds; fancy-regex accepts only constant-length ones. The migration needs one of
these: rewrite that rule (and any other rule that uses a bounded look-behind) or find a regex crate
that accepts them.

## Error recovery (not matched)

On a file that does not parse, the two parsers recover differently, so the trees differ:

- ANTLR keeps the rule it was in, adds an `error` node for the skipped tokens and goes on. In a Python
  file with an unclosed `def f(x:`, the rest of the file stays inside `funcdef > parameters`. In a
  Java method, `int x = ;` stays a `localVariableDeclaration` with an `error` child.
- tree-sitter wraps what it cannot fit in `ERROR` nodes, or inserts zero-width `MISSING` nodes. The
  shape pass does not know these:
  - In Python, an `ERROR` at module level turns into one `stmt` per raw child, kinds such as `?def`
    and `?identifier`, all with position 0:0.
  - In Java, more of the structure survives: the class and method are kept. But `int x = ;` loses the
    `= ` without a trace, `foo(1,;` keeps `foo` with a token of kind `'(1,'`, and the missing `;` after
    a field is a `''` token.

Rules run on these trees today (ANTLR recovery), so a migration must decide what a rule sees in a
broken file. Options: map `ERROR` to `error` and `MISSING` to the `<missing>` token, and accept that
the tree differs from ANTLR's; or skip rule checks on a file with syntax errors, as the diagnostics
already report it.

## Recommendation for #1037: go

All three criteria hold for both languages:

1. Every syntax fixture is identical (29/29), and so is every corpus file (1,725/1,725 files, 5.4
   million nodes).
2. 684 of 685 `forbidden-node` rules pass. The one failure is a regex feature, not the tree.
3. Parse plus shape is about 140× (Python) and 36× (Java) faster than a cold JVM.

Caveats to plan for:

- The shape pass is the contract with the rules, and each language needs a large one (1,500 lines
  for Python, 2,100 for Java), written against one grammar version. A grammar upgrade must rerun the
  corpus diff.
- Error recovery: decide what a broken file gives the rules (see above).
- Regex dialect: bounded look-behinds, and any other `java.util.regex` feature the rules use, need a
  check over every rule's regex.
- The pass reproduces ANTLR quirks on purpose (`instanceof` swallowing the binding name, greedy
  package names). Fixing them later changes what rules see.
