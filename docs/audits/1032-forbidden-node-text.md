# Audit of #1032: `forbidden-node` rules that match node text

Every rule below reads a regex over the text of a node (`text`, `parent-text`, `scope-text` and the other `*-text` conditions of `forbidden-node`). The contract test `crates/ward-cli/tests/forbidden_node_text_contract.rs` fails for any such rule that is not in `testdata/catalog/forbidden-node-text-allowlist.txt` with a reason, and for any allowlist line whose rule no longer uses text.

## Counts

- java: 1
- python: 1
- total: 217

## Replacement

The `forbidden-node` check has structured syntax-tree conditions (`crates/ward-analysis-engine/src/domain/check/shape.rs`). A `shape` is a pattern over the tree, never over joined text:

- `(kinds item ..)`: a node whose direct code children match the items in order (comments are not children). `..` is a gap of any number of children. `(| a b)` is an alternative, `(^ a)` matches the node or any descendant, `(! a)` a node that does not have the shape, `(& a b ..)` a node that has every shape, `(+ a)` as an item stands for one or more consecutive children that each match `a`.
- `kind` or `'token'` matches a node or token kind. `#a|b` matches an identifier-like leaf spelled `a` or `b`, so a string literal `"a"` never matches. `kind/regex/` applies a regex to one token leaf only (the value of an identifier, a number or a string literal), never to a whole node. `@chain` matches a name or a field chain. `$x` captures a token that a later `$x` must repeat (`$x@chain` and `$x:KIND` capture only a chain or a token of that kind); `$"x` binds a string literal without its quotes, or a template reference without its `$`, so `$"a` repeated meets the name `a`, the string `"a"` and the reference `$a`. `_` is any node.
- Keys: `shape` (any of), `not-shape`, `not-parent-shape`, `not-previous-shape` (the sibling before the `previous-of` node), `every-ancestor-shape` and `every-ancestor-not-shape` (for the ancestors named by `every-ancestor-kinds`).
- Also: `item*` repeats an item for any number of siblings, `!#a|b` is an identifier spelled otherwise, `$x:KIND` / `$"x:KIND` captures a token of that kind (single and double quotes of a string are dropped before comparing).
- `scope-shape` / `not-scope-shape` need (or must lack) a shape in the nearest enclosing function, or the file.

Rust (80 rules), C# (9 rules), Swift (96 rules), Kotlin (51 rules), Python (229 of 230 rules), TypeScript (146 rules) and JavaScript (128 rules) are converted: no allowlist line remains for them. Which condition replaces which regex family:

| regex family | replaced by |
|---|---|
| operator between operands (`==`, `&&`, `%`, `<<`) | an operator token child of a binary node, or `comparisonOperator` |
| method or function name (`.unwrap(`, `::new(`) | `#name` on the path or method segment of a call node |
| macro name (`dbg!`, `todo!`) | `#name` on the macro path, followed by `'!'` |
| attribute text (`#[allow(`) | `outerAttribute` with `#allow` inside the attribute path |
| import text (`use a::*`) | `useTree` with `'*'` after `'::'` |
| literal value (`"..."`, hex digits, suffixes) | `KIND/regex/` on one literal token |
| modifier order and presence (C# fields) | `'public'`, `'static'`, `'readonly'` tokens in `member_declaration`, with `every-ancestor-shape` for the visibility of the enclosing types |
| absence of a following token (`(?!.*throw)`) | `not-shape` with `(^ 'throw')` |
| call of a global or a method (`eval(`, `.substr(`) | `(singleExpression #eval arguments)`, `(singleExpression (singleExpression _ '.' #substr) arguments)` |
| the same operand twice (`a=a`, `a===a`, `x?x:y`) | `$a@chain` captures, repeated in the same shape |
| an option of an object argument (`secure:false`) | `(^ (propertyAssignment #secure ':' BooleanLiteral/^false$/))` inside an `argument` |
| a lookahead over the whole text (`(?!.*secure:)`) | `(& objectLiteral (! (^ #secure)))` |

Each converted rule's passing fixture holds the violating line once in a comment and once in a string literal. Java and Python are not converted yet; their rows stay `pending #1032 conversion`.

#1018 (`ward:java/bshift-wrong-add-priority`) is already the native `shift-of-sum` check and has string-literal cases in its passing fixture. #1021 (`ward:java/co-compareto-results-min-value`) still uses `text` and `scope-text` and is in the allowlist.

## Native checks that run a regex over source or node text

These are outside `forbidden-node` and were not changed. Counted as `JavaRegex::new` call sites per file (185 sites in 129 files); each site needs a reading to say whether the regex sees code text or a name. Most match names, paths or option values, which the issue leaves alone. The files with the most sites:

- `crates/ward-lang-node/src/domain/checks/lint/comments.rs`: 5
- `crates/ward-lang-jvm/src/application/checks/statements.rs`: 4
- `crates/ward-lang-jvm/src/application/checks/typed.rs`: 4
- `crates/ward-lang-jvm/src/domain/checks/kotlin/bugs/statements.rs`: 4
- `crates/ward-lang-node/src/domain/checks/lint/declarations.rs`: 4
- `crates/ward-lang-node/src/domain/checks/style/shell.rs`: 4
- `crates/ward-lang-python/src/application/checks/configured.rs`: 4
- `crates/ward-lang-swift/src/domain/summary.rs`: 4
- `crates/ward-native-gates/src/application/secrets.rs`: 4
- `crates/ward-analysis-engine/src/application/rule/subtypes.rs`: 3
- `crates/ward-analysis-engine/src/domain/check/unreferenced_name.rs`: 3
- `crates/ward-lang-jvm/src/domain/checks/foreach.rs`: 3
- `crates/ward-lang-node/src/domain/checks/lint/typed/void_promises.rs`: 3
- `crates/ward-lang-node/src/domain/checks/style/javadoc_method.rs`: 3
- `crates/ward-lang-node/src/domain/flow/marks.rs`: 3
- `crates/ward-lang-swift/src/domain/checks/conditions.rs`: 3
- `crates/ward-analysis-engine/src/application/rule/generic.rs`: 2
- `crates/ward-analysis-engine/src/domain/check/sources.rs`: 2
- `crates/ward-lang-jvm/src/application/checks/declared_state.rs`: 2
- `crates/ward-lang-jvm/src/application/checks/modifiers.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/api_usage.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/branches.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/classes_more.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/kotlin/tree.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/literal_argument.rs`: 2

The full list: `git grep -c 'JavaRegex::new' -- 'crates/*/src/*' ':!*semgrep*'`.

## Rules


### java

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:java/dls-dead-local-increment-in-return | methodDeclaration | `text=(?:int\|long\|short\|byte\|char\|Integer\|Long)(\w+)[=;,)][\s\S]*return\1(?:\+\+\|--);` | pending #1032 conversion |

### python

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:python/use-implicit-booleaness-not-comparison | comparison | `text=(?:==\|!=)(?:\[\]\|\{\}\|\(\)\|''\|""\|list\(\)\|dict\(\)\|tuple\(\)\|set\(\)\|str\(\))\|^(?:\[\]\|\{\...` | kept: the not-scope-text guard substitutes the compared name into the scope regex, which no shape expresses |
