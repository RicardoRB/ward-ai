# Logic that the language crates repeat (#1402)

The modules `sites`, `lowering` (with `loops`, `control` and `body`), `accesses`, `refs` and
`flag_parameter` (with its callers and facts) of the six language crates, and the modules found with
the same role (`syntax`, `trees`, `builtins`, codecs), compared by their bodies.

- **same logic**: the same steps on the same types; what differs can come in as data.
- **same shape, different data**: the same outline, but the steps follow the node kinds, child
  positions or names of one grammar, so a shared form would be an outline around hooks that hold
  almost all of the code.
- **different**: the same name or role, other work.

Crate names are short: `jvm` is Java and Kotlin, `node` is TypeScript and JavaScript.

## Functions in three or more crates

### sites

| Function | Answer | Crates | Reason |
|---|---|---|---|
| `of` (the sites of a node) | same shape, different data | csharp, jvm, node, python, rust, swift | Collects by a walk of its own; five lines around `walk`. |
| `walk` | same shape, different data | csharp, jvm, node, python, rust, swift | Each stops at the bodies and kinds of its grammar. |
| `call` | same shape, different data | csharp, jvm, node, python | Callee, receiver and arguments are read from other children in each grammar. |
| `Chain::member`, `Chain::span`, `Chain` after a call | same logic | csharp, python, swift | Grows the path, qualifier, name and span of a member chain. The suffix text and the span join differ as data. |
| `new` (the constructor of the walker) | different | csharp, jvm, python, swift | Stores what that language knows of the file. |
| `site` (a `FlowSite` with its defaults) | same logic | csharp, jvm, node, python, rust, swift | Spells out the empty fields of a struct of `ward-analysis-api`. **Moved** (`FlowSite::new`). |
| receiver type of a call | same shape, different data | csharp, jvm, node, python, rust, swift | Each asks its own type facts. |
| literal sites, assignment to a member | same shape, different data | all six | Other literal kinds and assignment forms. |

### lowering

| Function | Answer | Crates | Reason |
|---|---|---|---|
| `new`, `lower` | same shape, different data | csharp, jvm, node, python, rust, swift | Builds a `ControlFlowBuilder` around the language's accesses and sites, records the entry, lowers the statements. |
| `statement` | same shape, different data | csharp, jvm, node, python, rust, swift | A `match` on node kinds. |
| `if_statement`, `while_statement`, `do_statement`, `for_statement`, for each, switch, try | same shape, different data | csharp, jvm, node, python, swift | Condition, body and clauses are found by other kinds and positions. The blocks and edges they share are already in the engine (`domain::flow::branches`) and the API (`ControlFlowBuilder`). |
| `jump` | same shape, different data | csharp, jvm, node, python | Already calls the builder's jump frames; what is left is reading the keyword and label. |
| `loop_body` | same logic | csharp, jvm, node, rust | The work is `branches::loop_body`, which jvm and node call through an identical 15-line adapter. csharp and rust have other bodies under the same name. |
| `compound` (a compound assignment) | different | jvm, node, python | Other operands and order. |

### accesses

| Function | Answer | Crates | Reason |
|---|---|---|---|
| `of`, `keyed`, `is_local` | same logic | csharp and swift (engine `ScopedAccesses`), jvm (Kotlin), rust | Local references inside a node, ordered by where they take effect. Kotlin and Rust each had a copy of the engine's code. **Moved.** |
| `parameters` | same logic | csharp, swift, jvm (Kotlin), rust | Parameter bindings declared in a span; Rust leaves out `self`. **Moved.** |
| `of` over a scope stack or a declaration table | different | jvm (Java), node, python | These languages resolve names themselves, without `UnitScopes`. |
| `declare`, `new` | same shape, different data | jvm, node, python | Java and Node keep a scope stack (two crates), Python one table. |
| `clean` (a write then a read of one declaration) | same logic | jvm, node, python | A few lines that build two `VariableAccess` values after each language's own lookup. |
| `write_ends` | same shape, different data | csharp, jvm (Kotlin), rust, swift | Node kinds of one grammar. |

### refs

No function name is in three crates. `types/refs` (jvm, node, swift) turns each language's types
into `TypeRef`; `api/refs` (csharp, rust) reads API references from tokens or text; openapi's
`rule/refs` is another thing. Answer: **different**. The nearest pair, `variables` and
`type_parameters` of csharp and rust, is two crates and reads other node kinds.

### flag_parameter

| Function | Answer | Crates | Reason |
|---|---|---|---|
| candidate functions (visibility, boolean type, decorators, arity) | same shape, different data | csharp, node, python, rust, swift | Each condition is a fact of one language. |
| `only_tested` (`is_only_tested`, `only_selects_branch`): the parameter has uses and all are tests | same logic | node, python, rust, swift | One line over the uses. What makes a use a test is found by each grammar. |
| `visit`, `of` (find the uses and the calls) | same shape, different data | csharp, node, python, rust, swift | Tree walks over other kinds. |
| a call passes a literal to the parameter | different | csharp, node, python, swift | Positions, keywords, labels and `params` follow other rules. |
| join over files | same shape, different data | csharp, node, swift | Reports when the declaring file or another one passes the literal; the facts and the way a call names its function differ. |

### Other modules with the same role

| Function | Answer | Crates | Reason |
|---|---|---|---|
| `builtins`: `of` (the names of a list file) | same logic | csharp, jvm, node, python, rust, swift | Trim, drop blank lines and `#` comments, collect. node also joins environments. |
| `child`, `children` | same logic | csharp, jvm, node, python, rust, swift | One iterator call over `SyntaxNode`. **Moved** (`child`, `children_of`). |
| `find` (first node of a kind at or below) | same logic | csharp, jvm, node, python, rust, swift | Four lines, also behind names such as `first_identifier`. **Moved** (`find_kind`). |
| `text` (leaves joined) | same shape, different data | csharp, jvm, node, rust, swift | Comments are left out by some and kept by others, and a comment has a language's kind. |
| `leaves`, `tokens` | same shape, different data | csharp, jvm, node, python, rust, swift | The same difference for comments. |
| `parts` (children without comments and errors) | same logic | jvm, node | Two crates only (Java and Kotlin count as one). |
| `between` / `join` (a span from two spans) | same logic | csharp, jvm, openapi, python, rust, swift, and the engine | Eight lines over `Span`. **Moved** (`through`). |
| `contains` / `covers` (a span inside another) | same logic | csharp, jvm, node, python, rust, and the engine | One line over `Span`. **Moved** (`covers`). |
| `may_throw` | same shape, different data | jvm, node, python, swift | Other call, creation and lambda kinds. |
| codecs of stored facts | different | csharp, jvm, node, swift | Four formats. One form would change stored entries and their `FORMAT`. |

## What was moved

### The accesses of the locals of a body

The accesses of the locals of a body (`of` and `parameters`). The engine's
`ScopedAccesses` already held this logic for C# and Swift, and Kotlin and Rust each had a copy of
it. It now has two more methods, `ordered` (the accesses with the offset where each takes effect)
and `locals` (the references to the body's locals inside a span), and takes the map of write ends
as an `Rc`, so the bodies of a file share one. No branch on the language.

- Kotlin keeps what is its own: it adds the implicit reads of an extension receiver at their
  offsets, drops what its view hides, and finds the write-then-read of a guarded name.
- Rust keeps what is its own: the binding nodes of its lowering, and `seen`, which leaves out what
  the lowering already lowered and turns a use in a closure into a capture. It drops `self` from
  the parameters.

| Lines of production code | added | removed |
|---|---|---|
| `ward-analysis-engine` | 40 | 14 |
| `ward-lang-jvm` | 11 | 70 |
| `ward-lang-rust` | 26 | 73 |
| total | 77 | 157 |

The engine also gains 21 lines of unit tests.

How each side reads: the two language files now hold only what differs from the shared rule, and
the rule for what is a local, and where a write counts, is written once. Each of them takes one
more step to read, since the ordering is in the engine.

Findings: `crates/ward-parity/findings.sh --base origin/0.14.2 java kotlin rust` says every
finding is the same (1597 rules run for Java, 368 for Kotlin, 892 for Rust). On the five Kotlin and four Rust corpus projects, `ward check` with the `strict`
preset and `--max-findings all` gives the same findings with both binaries (34,767 in Kotlin and
6,095 in Rust, low confidence included).

### Lookups, relations and sites, into `ward-analysis-api`

Methods next to their types, so that a crate divided off a language crate does not copy them again:

| Method | Is | Copies removed |
|---|---|---|
| `SyntaxNode::child` | the first direct child of a kind | 34 functions, and the wrappers that ask for one fixed kind |
| `SyntaxNode::children_of` | the direct children of a kind | 7 functions |
| `SyntaxNode::find_kind` | the first node of a kind at or below, the node itself included | 9 functions, and the `first_identifier` wrappers |
| `Span::covers` | whether a span lies within another, ends included | 20 functions, and the bodies of four that take a node |
| `Span::through` | from the start of one span to the end of another, else the first | 8 functions, and the body of one over tokens |
| `FlowSite::new` | a site with no qualifier, receiver type, annotations or arguments | 26 literals that spelled out two or more of these |

A literal built with `..FlowSite::new(..)` no longer fails to compile when `FlowSite` gets a field;
the new field takes the value that `new` gives it. Literals that set all but one of the four are
unchanged, since the constructor would save nothing there.

Production lines of the crates, against the first move: about 4,990 added and 5,650 removed, 662
fewer. Most of both are call sites rewritten one for one. `ward-analysis-api` gains 60 lines and
102 lines of unit tests.

Kept local, because they do something else:

| Copy | What differs |
|---|---|
| `children` and `children_of` that return a `Vec` (jvm, node, python) | Their callers use the list. |
| node `types/tree`: `child`, `children`, `find` | Leave out comments and error nodes; `find` does not count the node itself. |
| `first_descendant` (Kotlin checks, node) | Does not count the node itself. |
| node `holds_offset`, python `region_holds` | Strict at the end. |
| node `scopes/imports` `site` | Starts at the first token and falls back to the whole first node. |
| rust `values::joined`, swift `span_of` | Give no span when there is none, instead of the first. |
| kotlin `view::widened` | Moves the start. |
| relations over offset pairs or lists of spans (python `extents`, rust `suppression`) | Not a relation of two spans. |

Expressions such as `children.iter().find(..)` written in place, not as a function of their own, are
unchanged.

The move changes no algorithm. The second table under "Cost" gives the run times after it.

## Decided against

| Case | Reason |
|---|---|
| `only_tested` of flag_parameter | The shared part is `!uses.is_empty() && uses.all(..)`. A function for it says less than the line. |
| `Chain` of sites | The three differ in what ends a chain: csharp keeps a receiver and a `member` flag, python keeps the receiver but leaves the end of the span, swift has neither. A shared type needs each as an option, for about 15 lines saved in each crate, in code that decides which taint entries match. |
| `loop_body` adapter of jvm and node | Two crates (three need the same logic), and it is only the forwarding of the engine's trait. |
| `clean` | Each copy is the lookup, which differs, and two struct literals. A helper would save about six lines in each of three crates. |
| `builtins::of` | Identical, but five lines. The engine has no feature for a language's builtin names (`BuiltinNames` is a port of the API), so sharing adds a module for less code than it removes in all. |
| `text`, `leaves`, `tokens`, `may_throw` | What is left out is a fact of each grammar; one function would take it as a parameter at every call and read worse than eight local lines. |
| lowering of statements, sites walks, flag_parameter detection | Same shape, different data: the hooks would be the code. |
| codecs | Different formats; a change raises `FORMAT` and drops every cache. |

## Cost

Measured after the first move. `ward check` with the `strict` preset on a copy of one corpus project for each language whose
code changed, the binary of 0.14.2 (79df1d34f) and this one, both built with the same profile
(release without LTO), runs interleaved on 4 cores with nothing else running. Cold is an empty
cache; warm follows one added line in the largest source file. Wall-clock medians in seconds, with
the range, and median user CPU. Java has no changed code.

| Project | Run | Runs | 0.14.2 | this change |
|---|---|---|---|---|
| okio 3.18.2 (Kotlin, 344 files) | cold | 5 | 10.60 (9.93-11.19), 29.9 | 10.38 (9.95-10.54), 29.7 |
| okio 3.18.2 | warm | 5 | 3.74 (3.29-3.80), 5.6 | 3.34 (3.26-3.50), 5.0 |
| tokio 1.54.1 (Rust, 811 files) | cold | 10 | 14.33 (13.61-14.51), 44.3 | 14.21 (13.59-15.07), 44.0 |
| tokio 1.54.1 | warm | 10 | 2.35 (2.25-2.92), 2.7 | 2.35 (2.33-2.66), 2.7 |

A first round of five runs of tokio gave 18.28 against 18.90 cold and 3.42 against 3.37 warm, with
overlapping ranges; the ten runs above repeat it.

After both moves, five other projects, seven interleaved runs of each binary, built with the
`compare` profile, on 4 cores with nothing else running. Medians of wall-clock time in seconds with
the range, and median user CPU. The ranges overlap in every row, and the differences go both ways,
so a difference of a few per cent cannot be told from noise here.

| Language | Run | 0.14.2 | both moves |
|---|---|---|---|
| Java | cold | 50.81 (45.12-56.20), 183.0 | 52.35 (45.10-61.30), 192.2 |
| Java | warm | 5.00 (4.62-5.47), 9.8 | 4.83 (4.72-5.15), 9.5 |
| TypeScript | cold | 21.07 (18.56-24.63), 77.6 | 19.49 (18.63-21.71), 71.1 |
| TypeScript | warm | 3.61 (3.17-3.94), 5.8 | 3.27 (3.10-3.94), 5.5 |
| Python | cold | 11.83 (8.89-12.72), 43.2 | 11.03 (8.48-12.64), 40.0 |
| Python | warm | 1.70 (1.53-2.10), 3.3 | 1.82 (1.50-1.89), 3.5 |
| C# | cold | 2.62 (2.47-2.76), 8.5 | 2.70 (2.53-2.81), 8.7 |
| C# | warm | 0.81 (0.79-0.84), 1.0 | 0.81 (0.80-0.90), 1.1 |
| Swift | cold | 3.97 (3.88-4.43), 11.9 | 4.16 (3.80-4.41), 12.2 |
| Swift | warm | 0.78 (0.76-0.83), 1.0 | 0.79 (0.75-0.87), 1.0 |
