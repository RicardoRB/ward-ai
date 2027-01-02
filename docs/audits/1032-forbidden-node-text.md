# Audit of #1032: `forbidden-node` rules that match node text

No `forbidden-node` rule reads a regex over the text of a node any more (`text`, `parent-text`, `scope-text` and the other `*-text` conditions of `forbidden-node`). The contract test `crates/ward-cli/tests/forbidden_node_text_contract.rs` fails for any such rule that is not in `testdata/catalog/forbidden-node-text-allowlist.txt` with a reason, and for any allowlist line whose rule no longer uses text. The allowlist is empty (header only); keep the file so that a new text rule needs an explicit, reasoned line.

## Counts

- rules still on the allowlist: 0 (java 0, python 0)
- rules converted by #1032: every `forbidden-node` rule of Java, Kotlin, Python, TypeScript, JavaScript, Swift, Rust and C#

## Replacement

The `forbidden-node` check has structured syntax-tree conditions (`crates/ward-analysis-engine/src/domain/check/shape.rs`). A `shape` is a pattern over the tree, never over joined text:

- `(kinds item ..)`: a node whose direct code children match the items in order (comments are not children). `..` is a gap of any number of children. `(| a b)` is an alternative, `(^ a)` matches the node or any descendant, `(! a)` a node that does not have the shape, `(& a b ..)` a node that has every shape, `(+ a)` as an item stands for one or more consecutive children that each match `a`.
- `kind` or `'token'` matches a node or token kind. `#a|b` matches an identifier-like leaf spelled `a` or `b`, so a string literal `"a"` never matches. `kind/regex/` applies a regex to one token leaf only (the value of an identifier, a number or a string literal), never to a whole node. `@chain` matches a name or a field chain. `$x` captures a token that a later `$x` must repeat (`$x@chain` and `$x:KIND` capture only a chain or a token of that kind); `$"x` binds a string literal without its quotes, or a template reference without its `$`, so `$"a` repeated meets the name `a`, the string `"a"` and the reference `$a`. `_` is any node.
- Keys: `shape` (any of), `not-shape`, `not-parent-shape`, `previous-shape` and `not-previous-shape` (the sibling before the `previous-of` node must have one of them, or none; `previous-skip-shape` names siblings these two look past), `every-ancestor-shape` and `every-ancestor-not-shape` (for the ancestors named by `every-ancestor-kinds`).
- Also: `item*` repeats an item for any number of siblings, `!#a|b` is an identifier spelled otherwise, `$x:KIND` / `$"x:KIND` captures a token of that kind (single and double quotes of a string are dropped before comparing).
- `scope-shape` / `not-scope-shape` need (or must lack) a shape in the nearest enclosing function, or the file.

Rust (80 rules), C# (9 rules), Swift (96 rules), Kotlin (51 rules), Python (230 rules), TypeScript (146 rules), JavaScript (128 rules) and Java are converted: no allowlist line remains. Which condition replaces which regex family:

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

Each converted rule's passing fixture holds the violating line once in a comment and once in a string literal.

The last two rules needed the name of the matched node inside the scope condition, which `scope-shape` / `not-scope-shape` now read from the `$name` captures of the shape that matched (`Shape::bindings`, `Shape::matches_with`):

- `ward:java/dls-dead-local-increment-in-return`: the node is `(expression $v:IDENTIFIER '++'|'--')` whose parent is a `return` statement; the scope shape needs a local variable or parameter `$v` of an integral type in the nearest method.
- `ward:python/use-implicit-booleaness-not-comparison`: the node is a comparison of a name or field chain `$n` with an empty literal or constructor call; the scope shapes need `$n` to be assigned or annotated as a list, dict, set, tuple or str (or read with an empty `.get` default, or looped over `.split`), and the not-scope shapes exclude a name read with a one-argument `.get`, annotated optional, or compared with `None`. Behavior changes: the dead branch of the old regex (an empty literal on the left, which never fired because the name came from the left operand), a left operand that is not a plain name or field chain (`response["errors"] == []`) and a chain of comparisons no longer match; a `.` in the name is no longer a regex wildcard.

#1018 (`ward:java/bshift-wrong-add-priority`) is already the native `shift-of-sum` check and has string-literal cases in its passing fixture. #1021 (`ward:java/co-compareto-results-min-value`) is converted as well.

## Native checks that run a regex over source or node text

These are outside `forbidden-node`. `git grep -n 'JavaRegex::new\|Regex::new' -- 'crates/*/src/*' ':!*semgrep*'` finds 304 lines (the earlier count of 185 was `JavaRegex::new` alone; the check files also reach their regexes through a local `regex(source)` helper, so the literals are what matter). Classes: (a) a name, an identifier or one token, or an anchored pattern over a fixed-shape snippet whose character classes cannot take a string literal or a comment; (b) config, paths, build files, messages, option values, comments and doc text that the rule reads on purpose; (c) an unanchored or `.*` pattern over the text of a whole code node, where a string literal or a comment can hold the pattern.

| group | sites | class | notes |
|---|---|---|---|
| `ward-cli` (init, project, doctor, agent, analysis manifests) | 50 | b | build files, versions, paths, Gradle and Maven text, Swift manifests |
| `ward-native-gates` (build policy, dependency, license, secrets) | 49 | b | build and lock files, licenses; the secret rules are `TEXT` rules |
| `ward-regex-parity` | 2 | b | test tool |
| `ward-analysis-engine` (rule options, glob, regex engine, sources, unreferenced names) | 23 | b | patterns of rule options and paths; `unreferenced_name` reads javadoc and KDoc text |
| `ward-lang-openapi`, `ward-lang-android` | 7 | b | schema patterns, XML resource references |
| `ward-lang-python/application`, `ward-lang-jvm/application`, `ward-lang-node/application`, `ward-lang-node/project` | 27 | b | the regex options of rule bodies compiled once; node config text |
| `ward-lang-rust` | 8 | a | one whole attribute (`#[allow(..)]`), one path attribute, one identifier |
| `ward-lang-swift` | 13 | a | anchored header and signature patterns, one comment pragma pattern |
| `ward-lang-python` (domain) | 8 | a | anchored literal and call shapes, one regex over an f-string target |
| `ward-lang-node` (checks 23, flow 15) | 38 | a (1 c) | anchored statement patterns, type annotation text, import statements, content-type literals |
| `ward-lang-jvm` (checks 69, flow 10) | 79 | a (2 c) | anchored whole-text patterns over expressions and statements; javadoc patterns read comments (b) |
| total | 304 | a 143, b 158, c 3 | |

The review read every pattern literal of the Java and Node check modules (the helper `regex(source)` of each file) and flagged the ones that are unanchored or use `.*` over a whole node. Fixed (class c, all in rules of the `standard` preset), each with a passing fixture that holds the pattern in a string literal and a comment:

| site | rule | change |
|---|---|---|
| `crates/ward-lang-jvm/src/domain/checks/classes/class_shape.rs` (`return this.x;` inside `next()`) | `ward:java/pz-dont-reuse-entry-objects-in-iterators` | reads the value of each `return` statement node instead of a regex over the method text |
| `crates/ward-lang-jvm/src/domain/checks/security/security_checks.rs` (`System.getSecurityManager().check..`) | `ward:java/vsc-vulnerable-security-check-methods` | anchors the call pattern to the start of an `expression` node instead of searching the method text |
| `crates/ward-lang-node/src/domain/checks/style/javadoc_method.rs` (`return[^;}]`) | `ward:typescript/javadoc-method`, `ward:javascript/javadoc-method` | looks for a `returnStatement` with an `expressionSequence` instead of a regex over the function text |

Not individually proven and left as they are (anchored at the start or the end, or over a token that cannot hold a quote, so a string or comment cannot make them match, or not reached by a `standard` rule): the end-anchored `\.(isAnnotationPresent|getAnnotation..)\(..\.class\)$` of `non-runtime-annotation`, the `\bclass\s+(\w+)..` header pattern of `crates/ward-lang-jvm/src/domain/checks/kotlin/bugs/statements.rs`, `[\w.]+\.getRequestURI\(\)` of `crates/ward-lang-jvm/src/domain/flow/calls.rs` (taint source text), `(\w+)\.class` of `lifecycle.rs`, `Modifier\.([A-Z_]+)` of `junit_serial.rs` and `statements.rs`, and the unanchored `import ..from ..` patterns of `crates/ward-lang-node/src/domain/flow/imports.rs`. They read as class (a), but a later pass with a string-literal fixture each would settle them. The Swift, Python and Rust sites were classified from their patterns and call sites without a fixture per site.

## Rules

No rule remains. Earlier lists of Java and Python rules are removed with their allowlist lines.
