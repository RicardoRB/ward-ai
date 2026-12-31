# Audit: documented exceptions of the Python rules (#1415)

## Sources

The documentation sites of the counterparts (pylint.readthedocs.io, checkstyle.org, docs.pmd-code.org, detekt.dev, eslint.org, learn.microsoft.com) cannot be reached from the network of this review; docs.astral.sh was allowed late, and its rule pages were read in a second round. Nothing here comes from memory.

- pylint: the documentation inside its 4.2.1 source distribution on PyPI: the option list with its defaults (`doc/user_guide/configuration/all-options.rst`), the `details.rst` and `pylintrc` of each message and the changelog (`doc/whatsnew`), whose "false positive" entries are exceptions that somebody reported. No code, test or example program was read. The short description of each message is generated from code and is not in those files, so an exception stated only there is missed.
- vulture: the README of its 2.16 source distribution.
- ruff: its rule pages on docs.astral.sh. No code or test behind their links was opened.
- Every other counterpart: not reviewed.

Thresholds (`max-*`, `min-*`) are configuration, not exceptions, and are not listed.

## Method

Each exception got a small file of its own, written in Ward's words, and the built `ward` checked it with the rule selected. The verdicts:

- **covered by a fixture case**: the `passing` fixture already holds it.
- **not reported**: Ward is already right, but the fixture holds no such case.
- **real false positive**: Ward reports code where the report is wrong. These are fixed.
- **taste**: the exception only makes the rule quieter. The rule does not change; see the owner's table.
- **finding is right**: the probe went past the exception, and what Ward reports is a true defect of the rule's kind.
## Reviewed rules

Preset rules first, opt-in rules last. "none found" means the documentation read names no exception that could be turned into a case.

### standard and strict

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `abstract-class-instantiated` | pylint | none found | |
| `abstract-method` | pylint | protocol base | not reported |
|  |  | implemented through assignment | not reported |
| `anomalous-unicode-escape-in-string` | pylint | none found | |
| `arguments-differ` | pylint | init subclass | not reported |
|  |  | positional only override | not reported |
|  |  | typing overload stubs | not reported |
|  |  | overridden method with overloads | not reported |
|  |  | constructor family | not reported |
| `arguments-out-of-order` | pylint | none found | |
| `arguments-renamed` | pylint | none found | |
| `assert-on-string-literal` | pylint, ruff | none found | |
| `assigning-non-slot` | pylint, ruff | generic base | not reported |
|  |  | class attribute reassigned | not reported |
|  |  | unknown base | not reported |
|  |  | setattr defined | real false positive, fixed |
|  |  | inherited descriptor | not reported |
|  |  | forwarding setattr | finding is right |
| `assignment-from-no-return` | pylint | coroutine | not reported |
|  |  | only raises | not reported |
|  |  | ends in raise | not reported |
|  |  | property-like decorator outside class | not reported |
| `assignment-from-none` | pylint | none found | |
| `attribute-defined-outside-init` | pylint | unknown base | not reported |
|  |  | narrowed object | not reported |
|  |  | property call setter | real false positive, fixed |
|  |  | helper from init | covered by a fixture case |
|  |  | initialised by setattr | not reported |
|  |  | test setup and post init | not reported |
|  |  | mixin | taste |
|  |  | decorator setter | covered by a fixture case |
| `bad-builtin` | pylint | shadowed map | real false positive, fixed |
| `bad-chained-comparison` | pylint | none found | |
| `bad-classmethod-argument` | pylint, ruff | none found | |
| `bad-dunder-name` | pylint | user index | not reported |
|  |  | suppress context | not reported |
|  |  | aiter and newer protocol names | real false positive, fixed |
|  |  | library protocols | taste |
| `bad-except-order` | pylint | none found | |
| `bad-exception-cause` | pylint | unknown cause bases | not reported |
| `bad-format-string-key` | pylint | none found | |
| `bad-mcs-classmethod-argument` | pylint | none found | |
| `bad-mcs-method-argument` | pylint | none found | |
| `bad-open-mode` | pylint, ruff | none found | |
| `bad-reversed-sequence` | pylint | dict subclass with reversed | not reported |
| `bad-staticmethod-argument` | pylint, ruff | none found | |
| `bad-super-call` | pylint | non direct parent | not reported |
| `bad-thread-instantiation` | pylint | none found | |
| `bare-name-capture-pattern` | pylint | guard used | not reported |
| `binary-op-exception` | pylint, ruff | none found | |
| `broad-exception-raised` | pylint, ruff | none found | |
| `chained-comparison` | pylint, ruff | none found | |
| `chained-comparison-all-equal` | pylint | none found | |
| `class-variable-slots-conflict` | pylint | annotation only | not reported |
| `collapsible-else-if` | pylint, ruff | none found | |
| `compare-to-empty-string` | pylint, ruff | chained comparison | real false positive, fixed |
|  |  | chained mixed | real false positive, fixed |
| `comparison-of-constants` | pylint | none found | |
| `comparison-with-callable` | pylint | typing constants | not reported |
|  |  | callable that raises | not reported |
| `comparison-with-itself` | pylint, ruff | none found | |
| `condition-evals-to-constant` | pylint | none found | |
| `confusing-consecutive-elif` | pylint | none found | |
| `confusing-with-statement` | pylint | none found | |
| `consider-math-not-float` | pylint | none found | |
| `consider-merging-isinstance` | pylint | none found | |
| `consider-refactoring-into-while-condition` | pylint | none found | |
| `consider-swap-variables` | pylint, ruff | none found | |
| `consider-ternary-expression` | pylint, ruff | none found | |
| `consider-using-assignment-expr` | pylint | none found | |
| `consider-using-dict-items` | pylint, ruff | delete by key | not reported |
|  |  | reassigned entry | real false positive, fixed |
| `consider-using-enumerate` | pylint | none found | |
| `consider-using-f-string` | pylint, ruff | left side not a string | not reported |
| `consider-using-from-import` | pylint, ruff | none found | |
| `consider-using-get` | pylint, ruff | none found | |
| `consider-using-in` | pylint, ruff | none found | |
| `consider-using-join` | pylint | none found | |
| `consider-using-max-builtin` | pylint | none found | |
| `consider-using-min-builtin` | pylint, ruff | none found | |
| `consider-using-sys-exit` | pylint | exit imported from sys | covered by a fixture case |
|  |  | local import | not reported |
| `consider-using-ternary` | pylint | sequence based | covered by a fixture case |
| `consider-using-tuple` | pylint | none found | |
| `consider-using-with` | pylint, ruff | ternary with with | real false positive, fixed |
|  |  | exit stack | not reported |
|  |  | executors | not reported |
|  |  | returned | covered by a fixture case |
|  |  | assigned in branches then with | real false positive, fixed |
|  |  | async exit stack | not reported |
|  |  | with after nested function | real false positive, fixed |
|  |  | branches never in with | finding is right |
|  |  | inside context manager | not reported |
| `contextmanager-generator-missing-cleanup` | pylint | yield in if else | not reported |
| `cyclic-import` | pylint | none found | |
| `declare-non-slot` | pylint | classvar without value | not reported |
| `dict-init-mutate` | pylint | none found | |
| `dict-iter-missing-items` | pylint, ruff | tuple keys | not reported |
| `disallowed-name` | pylint | loop and good names | not reported |
| `docstring-extraneous-parameter` | pylint, ruff | none found | |
| `docstring-extraneous-returns` | pylint, ruff | yield documented | not reported |
| `docstring-extraneous-yields` | pylint, ruff | none found | |
| `docstring-missing-exception` | pylint, ruff | undocumented raises accepted | not reported |
| `docstring-missing-returns` | pylint, ruff | none found | |
| `docstring-missing-yields` | pylint, ruff | none found | |
| `duplicate-argument-name` | pylint | none found | |
| `duplicate-string-formatting-argument` | pylint | none found | |
| `empty-comment` | pylint, ruff | none found | |
| `empty-docstring` | pylint, ruff | none found | |
| `eq-without-hash` | pylint | none found | |
| `expression-not-assigned` | pylint | none found | |
| `format-string-without-interpolation` | pylint | none found | |
| `function-redefined` | pylint | annotation then def | not reported |
|  |  | conditional | covered by a fixture case |
|  |  | dummy names | real false positive, fixed |
|  |  | singledispatch register | real false positive, fixed |
| `global-at-module-level` | pylint, ruff | none found | |
| `global-statement` | pylint, ruff | none found | |
| `global-variable-not-assigned` | pylint, ruff | import rebinds | real false positive, fixed |
|  |  | del | real false positive, fixed |
| `global-variable-undefined` | pylint | class name | not reported |
| `import-outside-toplevel` | pylint, ruff | none found | |
| `import-private-name` | pylint, ruff | annotations only all kinds | real false positive, fixed |
| `import-self` | pylint, ruff | none found | |
| `inconsistent-mro` | pylint | none found | |
| `inconsistent-return-statements` | pylint | exit and quit | not reported |
|  |  | raise in else | not reported |
|  |  | while true | not reported |
|  |  | sys exit | covered by a fixture case |
|  |  | argparse error | real false positive, fixed |
|  |  | noreturn annotation | real false positive, fixed |
|  |  | noreturn method via class | real false positive, fixed |
|  |  | noreturn method via self | real false positive, fixed |
|  |  | os exit | not reported |
| `inherit-non-class` | pylint | generic protocol | not reported |
|  |  | class getitem | not reported |
| `init-is-generator` | pylint | none found | |
| `invalid-all-object` | pylint, ruff | none found | |
| `invalid-bool-returned` | pylint, ruff | none found | |
| `invalid-bytes-returned` | pylint, ruff | none found | |
| `invalid-class-object` | pylint | unknown value | not reported |
| `invalid-enum-extension` | pylint | annotations only parent | not reported |
| `invalid-envvar-default` | pylint, ruff | converted | real false positive, fixed |
|  |  | kept | finding is right |
| `invalid-envvar-value` | pylint, ruff | none found | |
| `invalid-field-call` | pylint | none found | |
| `invalid-first-argument-name-for-method` | pylint, ruff | staticmethod alias | not reported |
|  |  | class getitem | not reported |
| `invalid-format-index` | pylint | none found | |
| `invalid-format-returned` | pylint | none found | |
| `invalid-getnewargs-ex-returned` | pylint | assigned name | not reported |
| `invalid-getnewargs-returned` | pylint | none found | |
| `invalid-hash-returned` | pylint, ruff | none found | |
| `invalid-index-returned` | pylint, ruff | none found | |
| `invalid-length-hint-returned` | pylint | none found | |
| `invalid-length-returned` | pylint, ruff | none found | |
| `invalid-match-args-definition` | pylint | none found | |
| `invalid-metaclass` | pylint | none found | |
| `invalid-overridden-method` | pylint | none found | |
| `invalid-repr-returned` | pylint | none found | |
| `invalid-sequence-index` | pylint | unknown base | not reported |
| `invalid-slice-index` | pylint | complex object | not reported |
| `invalid-slice-step` | pylint | none found | |
| `invalid-slots` | pylint | none found | |
| `invalid-slots-object` | pylint | none found | |
| `invalid-star-assignment-target` | pylint | none found | |
| `invalid-str-returned` | pylint, ruff | inferred returns | not reported |
| `invalid-unary-operand-type` | pylint | narrowing | not reported |
| `invalid-unicode-codec` | pylint | none found | |
| `isinstance-second-argument-not-valid-type` | pylint | unions | not reported |
| `keyword-arg-before-vararg` | pylint | positional only default | not reported |
| `kwarg-superseded-by-positional-arg` | pylint | none found | |
| `literal-membership` | pylint, ruff | none found | |
| `logging-f-string` | pylint, ruff | percent inside fstring | taste |
| `logging-format-truncated` | pylint | none found | |
| `logging-percent-format` | pylint, ruff | none found | |
| `logging-string-format` | pylint, ruff | format spec | taste |
| `logging-unsupported-format` | pylint | no arguments | not reported |
| `match-class-bind-self` | pylint | none found | |
| `match-class-positional-attributes` | pylint | none found | |
| `method-cache-max-size-none` | pylint | enum | real false positive, fixed |
| `method-hidden` | pylint | cached property | covered by a fixture case |
|  |  | private | finding is right |
|  |  | subclass defines | not reported |
|  |  | decorated property-like | taste |
| `misplaced-format-function` | pylint | none found | |
| `missing-class-docstring` | pylint, ruff | private | not reported |
| `missing-function-docstring` | pylint, ruff | private and dunder | not reported |
| `missing-kwoa` | pylint | overload | not reported |
|  |  | kwargs filled | not reported |
| `missing-module-docstring` | pylint, ruff | none found | |
| `missing-parentheses-for-call-in-test` | pylint | none found | |
| `modified-iterating-dict` | pylint | update existing key | not reported |
| `modified-iterating-list` | pylint, ruff | none found | |
| `modified-iterating-set` | pylint, ruff | none found | |
| `multi-line-summary-first-line` | pylint, ruff | none found | |
| `multiple-class-sub-patterns` | pylint | none found | |
| `named-expr-without-context` | pylint, ruff | none found | |
| `nan-comparison` | pylint, ruff | none found | |
| `nested-min-max` | pylint, ruff | nested lists | finding is right |
|  |  | inner keyword | real false positive, fixed |
| `no-classmethod-decorator` | pylint, ruff | none found | |
| `no-else-break` | pylint | none found | |
| `no-else-continue` | pylint | none found | |
| `no-else-raise` | pylint | none found | |
| `no-method-argument` | pylint | none found | |
| `no-self-use` | pylint, ruff | protocol generic | not reported |
|  |  | overload | not reported |
|  |  | self used before nested class | finding is right |
|  |  | builtin property | not reported |
|  |  | self used before nested function | not reported |
|  |  | self used before lambda and after class | not reported |
| `no-staticmethod-decorator` | pylint, ruff | none found | |
| `no-value-for-parameter` | pylint | staticmethod in class body | not reported |
|  |  | variadic | not reported |
|  |  | dunder new | not reported |
| `non-ascii-module-import` | pylint, ruff | none found | |
| `non-ascii-name` | pylint, ruff | none found | |
| `non-augmented-assignment` | pylint, ruff | chained | not reported |
| `non-iterator-returned` | pylint | none found | |
| `non-parent-init-called` | pylint | none found | |
| `non-str-assignment-to-dunder-name` | pylint | none found | |
| `nonlocal-without-binding` | pylint, ruff | none found | |
| `not-a-mapping` | pylint | dynamic getattr | not reported |
| `not-an-iterable` | pylint | async iterator | not reported |
|  |  | class attribute set later | not reported |
|  |  | ellipsis body function | not reported |
| `not-async-context-manager` | pylint | asynccontextmanager | not reported |
| `not-callable` | pylint | property unknown | not reported |
|  |  | namedtuple alias | not reported |
|  |  | functiontype | not reported |
|  |  | narrowed attribute | not reported |
| `not-context-manager` | pylint | none found | |
| `overlapping-except` | pylint | none found | |
| `overridden-final-method` | pylint | none found | |
| `pointless-exception-statement` | pylint | none found | |
| `pointless-string-statement` | pylint | type alias docstring | not reported |
| `positional-only-arguments-expected` | pylint | kwargs | not reported |
| `possibly-unused-variable` | pylint | none found | |
| `possibly-used-before-assignment` | pylint | exhaustive match | not reported |
|  |  | conditional import dotted | not reported |
|  |  | assert never | real false positive, fixed |
|  |  | noreturn call | covered by a fixture case |
|  |  | same test repeated | covered by a fixture case |
|  |  | stronger and test | real false positive, fixed |
|  |  | lambda parameter | not reported |
|  |  | assert never from extensions | real false positive, fixed |
| `potential-index-error` | pylint, ruff | starred | not reported |
| `prefer-typing-namedtuple` | pylint | none found | |
| `property-with-parameters` | pylint, ruff | none found | |
| `raising-format-tuple` | pylint | none found | |
| `raising-non-exception` | pylint | reused name | not reported |
|  |  | unknown bases | not reported |
| `redeclared-assigned-name` | pylint, ruff | none found | |
| `redefined-argument-from-local` | pylint, ruff | none found | |
| `redefined-builtin` | pylint | doc | not reported |
|  |  | local from allowed module | not reported |
| `redefined-loop-name` | pylint, ruff | none found | |
| `redefined-slots-in-subclass` | pylint, ruff | none found | |
| `redundant-keyword-arg` | pylint | partial class attribute | not reported |
| `redundant-u-string-prefix` | pylint, ruff | none found | |
| `redundant-unittest-assert` | pylint | none found | |
| `reimplemented-builtin` | pylint, ruff | none found | |
| `reimported` | pylint | none found | |
| `repeated-keyword` | pylint, ruff | none found | |
| `return-in-generator` | pylint, ruff | none found | |
| `return-in-init` | pylint, ruff | none found | |
| `self-assigning-variable` | pylint, ruff | none found | |
| `self-cls-assignment` | pylint | none found | |
| `shadowed-import` | pylint | none found | |
| `shallow-copy-environ` | pylint, ruff | none found | |
| `signature-differs` | pylint | variadics | not reported |
| `simplifiable-condition` | pylint | none found | |
| `simplifiable-if-expression` | pylint | none found | |
| `simplify-boolean-expression` | biome, checkstyle, pmd, pylint | multiple values | not reported |
| `single-string-used-for-slots` | pylint, ruff | none found | |
| `singledispatch-method` | pylint, ruff | none found | |
| `singledispatchmethod-function` | pylint, ruff | also staticmethod | not reported |
| `star-needs-assignment-target` | pylint | none found | |
| `stop-iteration-return` | pylint, ruff | count and cycle | not reported |
|  |  | default | not reported |
| `subclassed-final-class` | pylint | none found | |
| `subprocess-popen-preexec-fn` | pylint, ruff | none found | |
| `subprocess-run-check` | pylint | none found | |
| `super-init-not-called` | pylint | inherited init | not reported |
| `super-with-arguments` | pylint | none found | |
| `super-without-brackets` | pylint, ruff | none found | |
| `too-few-public-methods` | pylint | dataclass and friends | finding is right |
|  |  | attrs | not reported |
|  |  | unknown base | not reported |
|  |  | exception enum protocol abc | not reported |
| `too-many-ancestors` | pylint | collections abc | not reported |
| `too-many-boolean-expressions` | pylint, ruff | none found | |
| `too-many-branches` | pylint, ruff | none found | |
| `too-many-function-args` | pylint | dataclass generic alias | not reported |
|  |  | assigned in class | not reported |
| `too-many-instance-attributes` | pylint | none found | |
| `too-many-locals` | pylint, ruff | type parameters | not reported |
| `too-many-nested-blocks` | pylint, ruff | elif chain | not reported |
| `too-many-positional-arguments` | pylint, ruff | none found | |
| `too-many-positional-sub-patterns` | pylint | none found | |
| `too-many-public-methods` | pylint, ruff | none found | |
| `too-many-star-expressions` | pylint | none found | |
| `too-many-statements` | pylint, ruff | none found | |
| `too-many-try-statements` | pylint, ruff | none found | |
| `trailing-comma-tuple` | pylint | none found | |
| `triple-single-quotes` | pylint, ruff | none found | |
| `truncated-format-string` | pylint | none found | |
| `try-except-raise` | pylint | parent handler follows | covered by a fixture case |
|  |  | tuple in different namespace | real false positive, fixed |
|  |  | keyboard interrupt then exception | real false positive, fixed |
|  |  | unrelated sibling | finding is right |
|  |  | parent in later handler | covered by a fixture case |
|  |  | custom subclass | real false positive, fixed |
| `typevar-double-variance` | pylint, ruff | none found | |
| `typevar-name-incorrect-variance` | pylint, ruff | none found | |
| `typevar-name-mismatch` | pylint, ruff | none found | |
| `unbalanced-dict-unpacking` | pylint | none found | |
| `unbalanced-tuple-unpacking` | pylint | ambiguous call | not reported |
|  |  | exception args | not reported |
| `undefined-loop-variable` | pylint | enumerate | finding is right |
|  |  | else returns | not reported |
|  |  | else noreturn | not reported |
|  |  | annotations and defaults | not reported |
| `undocumented-param` | pylint, ruff | overload and escaped | real false positive, fixed |
|  |  | google next line and keyword args | real false positive, fixed |
|  |  | class refers to parameters | not reported |
|  |  | google next line only | not reported |
| `unexpected-keyword-arg` | pylint | dynamic classes | not reported |
|  |  | identity decorator above kwargs | not reported |
|  |  | decorator | not reported |
| `unexpected-special-method-signature` | pylint, ruff | init subclass | not reported |
| `ungrouped-imports` | pylint | os guard | not reported |
| `unhashable-member` | pylint | dict subclass key | not reported |
| `unnecessary-dict-index-lookup` | pylint, ruff | reassigned | not reported |
| `unnecessary-direct-lambda-call` | pylint, ruff | none found | |
| `unnecessary-dunder-call` | pylint, ruff | none found | |
| `unnecessary-ellipsis` | pylint, ruff | default argument and protocol | not reported |
| `unnecessary-list-index-lookup` | pylint, ruff | updated in nested loop | not reported |
| `unnecessary-negation` | pylint, ruff | sets and views | not reported |
| `unnecessary-pass` | pylint, ruff | none found | |
| `unpacking-non-sequence` | pylint | class attribute replaced | not reported |
| `unreachable` | pylint | noreturn coroutine | not reported |
|  |  | partial exit | not reported |
|  |  | overload noreturn | not reported |
|  |  | quitter instance | not reported |
| `unspecified-encoding` | pylint, ruff | uninferable mode | covered by a fixture case |
| `unsubscriptable-object` | pylint | class getitem and type checking | not reported |
|  |  | class attribute set through cls | not reported |
| `unsupported-assignment-operation` | pylint | optional reassigned in loop | not reported |
| `unsupported-delete-operation` | pylint | none found | |
| `unsupported-membership-test` | pylint | none found | |
| `unused-argument` | pylint | new and init | not reported |
|  |  | comprehension shadow | not reported |
|  |  | protocol and overload and stubs | not reported |
|  |  | nonlocal in returned nested | not reported |
|  |  | augmented assignment | not reported |
|  |  | singledispatch | not reported |
|  |  | override keyword only | not reported |
|  |  | ignored names | not reported |
|  |  | callbacks | taste |
| `unused-import` | pylint, vulture | six with metaclass | not reported |
|  |  | type checking | taste |
|  |  | type comments and strings | real false positive, fixed |
|  |  | keywords and metaclass | not reported |
|  |  | augmented and class assignment | not reported |
|  |  | all export and future | covered by a fixture case |
|  |  | underscore | taste |
| `unused-property` | vulture | getattr by name | not reported |
|  |  | percent locals and format | not reported |
| `use-implicit-booleaness-not-comparison` | pylint | chained | not reported |
| `use-implicit-booleaness-not-comparison-to-zero` | pylint | chained | not reported |
| `use-implicit-booleaness-not-len` | pylint, ruff | generator | real false positive, fixed |
| `use-maxsplit-arg` | pylint, ruff | index incremented and custom | real false positive, fixed |
| `use-sequence-for-iteration` | pylint | none found | |
| `use-yield-from` | pylint | yield value used | not reported |
| `used-before-assignment` | pylint | inner return annotation | not reported |
|  |  | loop except else continue | not reported |
|  |  | finally after all paths | not reported |
|  |  | same guard | not reported |
|  |  | type checking else | not reported |
|  |  | walrus return and containers | finding is right |
|  |  | except defines annotated after return | not reported |
|  |  | else returns | not reported |
|  |  | walrus ternary test | not reported |
|  |  | pattern guard | not reported |
|  |  | else exits | not reported |
|  |  | star import every branch | not reported |
|  |  | class body names | not reported |
|  |  | later target and with targets | not reported |
|  |  | comprehension condition walrus | not reported |
|  |  | nested lambdas and homonyms | not reported |
| `used-prior-global-declaration` | pylint, ruff | none found | |
| `useless-else-on-loop` | pylint, ruff | nested break | finding is right |
| `useless-import-alias` | pylint, ruff | package reexport | not reported |
| `useless-object-inheritance` | pylint, ruff | none found | |
| `useless-parent-delegation` | pylint | defaults | real false positive, fixed |
| `useless-return` | pylint, ruff | only return | covered by a fixture case |
| `useless-with-lock` | pylint, ruff | none found | |
| `using-constant-test` | pylint | unknown decorator | not reported |
| `while-used` | pylint | none found | |
| `wrong-import-order` | pylint | none found | |

### opt-in

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `assert-tuple` | pylint, ruff | none found | |
| `avoid-star-import` | biome, checkstyle, detekt, errorprone, ktlint, pmd, pylint, ruff | none found | |
| `await-outside-async` | pylint, ruff | none found | |
| `bad-str-strip-call` | pylint, ruff | none found | |
| `bad-string-format-character` | pylint, ruff | a | not reported |
| `bad-string-format-type` | pylint, ruff | subclasses and i and a | not reported |
| `bare-except` | pylint, ruff | none found | |
| `bidirectional-unicode` | pylint, ruff | none found | |
| `break-outside-loop` | pylint, ruff | none found | |
| `complexity` | checkstyle, detekt, eslint, pmd, pylint, ruff, swiftlint | try statements | not reported |
| `debugger` | pylint, ruff | none found | |
| `duplicate-bases` | pylint, ruff | none found | |
| `duplicate-code` | cpd, jscpd, pylint | none found | |
| `duplicate-try-block-exception` | pylint, ruff | none found | |
| `duplicate-value` | pylint, ruff | none found | |
| `empty-statement` | checkstyle, pmd, pylint | fstring continuation | not reported |
| `except-with-non-exception-classes` | pylint, ruff | tuples | not reported |
| `exec-builtin` | pylint, ruff | none found | |
| `f-string-missing-placeholders` | pylint, ruff | template | not reported |
| `file-length` | biome, checkstyle, eslint, pylint, swiftlint | none found | |
| `function-uses-loop-variable` | pylint, ruff | keyword only default | not reported |
| `hidden-field` | checkstyle, eslint, pylint, typescript-eslint | except and type checking | taste |
|  |  | pytest fixture | covered by a fixture case |
| `illegal-catch` | checkstyle, detekt, pmd, pylint, ruff | none found | |
| `in-dict-keys` | pylint, ruff | none found | |
| `invalid-all-format` | pylint, ruff | list builtins | not reported |
|  |  | concatenated | not reported |
| `invalid-character-backspace` | pylint, ruff | none found | |
| `invalid-character-esc` | pylint, ruff | none found | |
| `invalid-character-nul` | pylint, ruff | none found | |
| `invalid-character-sub` | pylint, ruff | none found | |
| `invalid-character-zero-width-space` | pylint, ruff | none found | |
| `invalid-escape-sequence` | pylint, ruff | none found | |
| `is-literal` | pylint, ruff | none found | |
| `jump-statement-in-finally` | pylint, ruff | none found | |
| `lambda-assignment` | pylint, ruff | none found | |
| `late-future-import` | pylint, ruff | none found | |
| `line-length` | checkstyle, detekt, eslint, ktlint, pylint, ruff, swiftlint | url and pragma | taste |
| `logging-too-few-args` | pylint, ruff | none found | |
| `logging-too-many-args` | pylint, ruff | none found | |
| `magic-number` | checkstyle, detekt, eslint, pylint, ruff | default valid values | not reported |
| `misplaced-bare-raise` | pylint, ruff | none found | |
| `module-import-not-at-top-of-file` | pylint, ruff | guarded blocks | taste |
|  |  | guarded import | not reported |
| `multi-value-repeated-key-literal` | pylint, ruff | none found | |
| `multiple-imports-on-one-line` | pylint, ruff | none found | |
| `mutable-argument-default` | pylint, ruff | none found | |
| `no-else-return` | biome, eslint, pylint | none found | |
| `none-comparison` | pylint, ruff | none found | |
| `parameter-count` | biome, checkstyle, detekt, eslint, pylint, ruff, swiftlint, typescript-eslint | get and self | not reported |
| `percent-format-expected-mapping` | pylint, ruff | none found | |
| `percent-format-extra-named-arguments` | pylint, ruff | none found | |
| `percent-format-missing-argument` | pylint, ruff | none found | |
| `percent-format-mixed-positional-and-named` | pylint, ruff | none found | |
| `percent-format-positional-count-mismatch` | pylint, ruff | mixed and starred | not reported |
|  |  | manual and attribute | not reported |
| `private-member-access` | pylint, ruff | allowed forms | real false positive, fixed |
|  |  | inside special methods | real false positive, fixed |
|  |  | class name and namedtuple | finding is right |
| `raise-literal` | pylint, ruff | none found | |
| `raise-not-implemented` | pylint, ruff | none found | |
| `raise-without-from-inside-except` | pylint, ruff | none found | |
| `regex-flag-alias` | pylint, ruff | none found | |
| `request-without-timeout` | pylint, ruff | other libraries | not reported |
| `return-count` | checkstyle, detekt, pmd, pylint, ruff | none found | |
| `return-outside-function` | pylint, ruff | none found | |
| `simplify-boolean-return` | checkstyle, pmd, pylint, ruff | subscript | not reported |
| `single-line-implicit-string-concatenation` | pylint, ruff | raw with plain and multiline | taste |
| `string-dot-format-extra-named-arguments` | pylint, ruff | none found | |
| `string-dot-format-invalid-format` | pylint, ruff | none found | |
| `string-dot-format-missing-arguments` | pylint, ruff | none found | |
| `string-dot-format-mixing-automatic` | pylint, ruff | none found | |
| `suspicious-eval-usage` | pylint, ruff | none found | |
| `todo-comment` | checkstyle, detekt, eslint, pylint, ruff, swiftlint | docstring and commented code | taste |
| `trailing-whitespace` | detekt, pylint | none found | |
| `type-comparison` | pylint, ruff | in operator | not reported |
| `unary-prefix-increment-decrement` | pylint, ruff | parens | not reported |
| `undefined-export` | pylint, ruff | none found | |
| `undefined-name` | pylint, ruff | loop variable shadow | not reported |
|  |  | generics and class scope | not reported |
|  |  | walrus annotated comprehension | not reported |
|  |  | metaclass reuse | not reported |
| `unnecessary-collection-call` | pylint, ruff | none found | |
| `unnecessary-comprehension` | pylint, ruff | none found | |
| `unnecessary-comprehension-in-call` | pylint, ruff | async comprehension | real false positive, fixed |
| `unnecessary-lambda` | errorprone, pylint, ruff | keyword and reassigned | real false positive, fixed |
| `unnecessary-list-comprehension-dict` | pylint, ruff | not convertible | real false positive, fixed |
| `unnecessary-list-comprehension-set` | pylint, ruff | none found | |
| `unused-class` | vulture | getattr by name | not reported |
|  |  | all export | not reported |
|  |  | decorated registration | not reported |
| `unused-local-variable` | biome, checkstyle, errorprone, eslint, pmd, pylint, ruff, typescript-eslint, vulture | dummy names | taste |
|  |  | same name in except handlers | not reported |
|  |  | lambda default and match | not reported |
|  |  | namespace | not reported |
|  |  | string annotation | not reported |
|  |  | nonlocal multi | not reported |
|  |  | type checking import | not reported |
|  |  | metaclass via call | not reported |
|  |  | underscore prefix | not reported |
|  |  | type annotation comprehension | taste |
| `unused-private-member` | detekt, pylint | cls access | not reported |
|  |  | class name and new and static and property | not reported |
|  |  | property access | not reported |
| `useless-expression` | pylint, ruff | none found | |
| `yield-from-in-async-function` | pylint, ruff | none found | |
| `yield-outside-function` | pylint, ruff | none found | |
| `yoda-conditions` | pylint, ruff | none found | |

## Reviewed from the Ruff rule pages

Read after the site was allowed: the description, the reasons, the known problems and the options of each page, not the examples. A verdict of "not reported" is a probe that Ward passes, before or after the merge of `origin/0.14.1`.

### Ruff pages: standard and strict

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `airflow-variable-get-outside-task` | ruff | inside task | not reported |
|  |  | inside execute | not reported |
| `assert` | ruff | type checking | real false positive, fixed |
| `async-function-with-timeout` | ruff | override | not reported |
| `bad-dunder-method-name` | ruff | override | real false positive, fixed |
| `boolean-default-value-positional-argument` | ruff | override | not reported |
| `boolean-type-hint-positional-argument` | ruff | override | not reported |
|  |  | operator | not reported |
|  |  | setter | not reported |
| `builtin-argument-shadowing` | ruff | override | real false positive, fixed |
|  |  | overload | real false positive, fixed |
| `builtin-attribute-shadowing` | ruff | override | not reported |
|  |  | unreferenced | not reported |
| `camelcase-imported-as-acronym` | ruff | convention | not reported |
| `camelcase-imported-as-constant` | ruff | one letter | not reported |
| `constant-imported-as-non-constant` | ruff | one letter | not reported |
| `context-manager-iterator` | ruff | not a generator | real false positive, fixed |
| `doc-line-too-long` | ruff | one word | not reported |
|  |  | ends with url | taste |
|  |  | ends with pragma | taste |
| `docstring-extraneous-exception` | ruff | abstract | not reported |
|  |  | stub | not reported |
| `fast-api-unused-path-parameter` | ruff | not an identifier | taste |
|  |  | alias | real false positive, fixed |
| `function-call-in-dataclass-default-argument` | ruff | newtype | real false positive, fixed |
|  |  | field | not reported |
| `implicit-class-var-in-dataclass` | ruff | dummy | taste |
| `incorrectly-parenthesized-tuple-in-subscript` | ruff | typing | taste |
| `legacy-type-comment` | ruff | ignore | not reported |
| `manual-dict-comprehension` | ruff | reads itself | not reported |
| `manual-list-comprehension` | ruff | reads itself | not reported |
|  |  | conditional target | not reported |
| `manual-list-copy` | ruff | used inside | not reported |
| `missing-f-string-syntax` | ruff | docstring | not reported |
|  |  | keyword call | not reported |
|  |  | method on string | not reported |
|  |  | invalid | real false positive, fixed |
|  |  | not in scope | not reported |
|  |  | bad spec | taste |
|  |  | logging | not reported |
|  |  | gettext | not reported |
|  |  | fastapi path | not reported |
| `multiple-with-statements` | ruff | timeout | not reported |
|  |  | trio | taste |
|  |  | anyio | taste |
|  |  | async trio | taste |
| `mutable-class-default` | ruff | classvar | not reported |
| `non-empty-init-module` | ruff | docstring | not reported |
|  |  | imports and dunders | not reported |
|  |  | type checking | not reported |
|  |  | getattr | not reported |
| `non-pep695-generic-class` | ruff | nested | not reported |
| `non-pep695-generic-function` | ruff | nested | not reported |
|  |  | default | not reported |
| `numpy-deprecated-type-alias` | ruff | bool | real false positive, fixed |
| `overload-with-docstring` | ruff | stub | not reported |
| `print` | ruff | stderr | not reported |
| `private-type-parameter` | ruff | sunder | real false positive, fixed |
| `pytest-fixture-finalizer-callback` | ruff | factory | not reported |
| `pytest-patch-with-lambda` | ruff | uses arguments | not reported |
| `pytest-raises-too-broad` | ruff | check | real false positive, fixed |
| `pytest-raises-with-multiple-statements` | ruff | empty loop | not reported |
| `pytest-raises-without-exception` | ruff | match only | real false positive, fixed |
| `pytest-warns-with-multiple-statements` | ruff | empty loop | not reported |
| `quoted-annotation` | ruff | typing only | not reported |
| `quoted-type-alias` | ruff | subscript | taste |
|  |  | attribute | real false positive, fixed |
|  |  | third party subscript | real false positive, fixed |
| `raise-vanilla-args` | ruff | not implemented | real false positive, fixed |
| `raise-within-try` | ruff | not caught | not reported |
| `shebang-missing-python` | ruff | uv | real false positive, fixed |
|  |  | pytest | real false positive, fixed |
| `stdlib-module-shadowing` | ruff | nested package | not reported |
|  |  | nested | not reported |
|  |  | stub | not reported |
| `sys-exit-alias` | ruff | imported from sys | not reported |
| `try-except-in-loop` | ruff | new target | not reported |
| `try-except-pass` | ruff | typed | not reported |
| `unnecessary-paren-on-raise-exception` | ruff | call | not reported |
|  |  | module call | not reported |
| `unused-class-method-argument` | ruff | override | not reported |
| `unused-method-argument` | ruff | override | not reported |
|  |  | dummy | not reported |
| `unused-static-method-argument` | ruff | override | not reported |
| `used-dummy-variable` | ruff | dunder and underscore | not reported |
| `verbose-decimal-constructor` | ruff | float literal string | not reported |

No exception found (454): `access-annotations-from-class-dict`, `airflow-dag-no-schedule-argument`, `airflow-variable-name-task-id-mismatch`, `airflow3-removal`, `airflow3-suggested-to-move-to-provider`, `airflow3-suggested-update`, `ambiguous-unicode-character-comment`, `ambiguous-unicode-character-docstring`, `ambiguous-unicode-character-string`, `any-eq-ne-annotation`, `any-type`, `assert-with-print-message`, `assignment-in-assert`, `async-busy-wait`, `async-zero-sleep`, `asyncio-dangling-task`, `bad-exit-annotation`, `bad-file-permissions`, `banned-api`, `banned-import-alias`, `banned-import-from`, `banned-module-level-imports`, `blank-line-after-function`, `blank-line-before-class`, `blank-line-before-function`, `blank-lines-between-header-and-content`, `blocking-http-call-httpx-in-async-function`, `blocking-http-call-in-async-function`, `blocking-input-in-async-function`, `blocking-open-call-in-async-function`, `blocking-path-method-in-async-function`, `blocking-sleep-in-async-function`, `boolean-positional-value-in-call`, `builtin-import-shadowing`, `builtin-lambda-argument-shadowing`, `builtin-open`, `builtin-variable-shadowing`, `byte-string-usage`, `call-date-fromtimestamp`, `call-date-today`, `call-datetime-fromtimestamp`, `call-datetime-now-without-tzinfo`, `call-datetime-strptime-without-zone`, `call-datetime-today`, `call-datetime-utcfromtimestamp`, `call-datetime-utcnow`, `call-datetime-without-tzinfo`, `call-with-shell-equals-true`, `camelcase-imported-as-lowercase`, `cancel-scope-no-checkpoint`, `check-and-remove-from-set`, `class-as-data-structure`, `class-with-mixed-type-vars`, `collection-literal-concatenation`, `collections-named-tuple`, `commented-out-code`, `comparison-of-constant`, `convert-named-tuple-functional-to-class`, `convert-typed-dict-functional-to-class`, `create-subprocess-in-async-function`, `custom-type-var-for-self`, `dataclass-enum`, `datetime-min-max`, `datetime-timezone-utc`, `decimal-from-float-literal`, `default-factory-kwarg`, `del-attr-with-constant`, `delete-full-slice`, `deprecated-abc-decorator`, `deprecated-c-element-tree`, `deprecated-import`, `deprecated-mock-import`, `deprecated-unittest-alias`, `direct-logger-instantiation`, `django-all-with-model-form`, `django-exclude-with-model-form`, `django-extra`, `django-locals-in-render-function`, `django-model-without-dunder-str`, `django-non-leading-receiver-decorator`, `django-nullable-model-string-field`, `django-raw-sql`, `django-unordered-body-content-in-model`, `docstring-starts-with-this`, `docstring-tab-indentation`, `dunder-function-name`, `duplicate-class-field-definition`, `duplicate-entry-in-dunder-all`, `duplicate-isinstance-call`, `duplicate-literal-member`, `duplicate-union-member`, `empty-docstring-section`, `empty-type-checking-block`, `enumerate-for-loop`, `error-instead-of-exception`, `escape-sequence-in-docstring`, `exc-info-outside-except-handler`, `exception-without-exc-info`, `explicit-f-string-type-conversion`, `expr-and-false`, `expr-and-not-expr`, `expr-or-not-expr`, `expr-or-true`, `expressions-in-star-assignment`, `extraneous-parentheses`, `f-string-in-get-text-func-call`, `f-string-number-format`, `f-string-percent-format`, `fallible-context-manager`, `falsy-dict-get-fallback`, `fast-api-non-annotated-dependency`, `fast-api-redundant-response-model`, `first-word-uncapitalized`, `float-equality-comparison`, `for-loop-set-mutations`, `for-loop-writes`, `format-in-get-text-func-call`, `format-literals`, `future-required-type-annotation`, `future-rewritable-type-annotation`, `generator-return-from-iter-method`, `generic-not-last-base-class`, `glob`, `hardcoded-string-charset`, `if-else-block-instead-of-dict-lookup`, `if-exp-instead-of-or-operator`, `if-expr-min-max`, `if-expr-with-false-true`, `if-expr-with-true-false`, `if-expr-with-twisted-arms`, `if-key-in-dict-del`, `if-with-same-arms`, `implicit-optional`, `implicit-return-value`, `implicit-string-concatenation-in-collection-literal`, `in-empty-collection`, `incorrect-blank-line-after-class`, `incorrect-blank-line-before-class`, `incorrect-decorator-order`, `incorrect-dict-iterator`, `incorrect-section-order`, `indented-form-feed`, `int-on-sliced-str`, `invalid-assert-message-literal-argument`, `invalid-get-logger-argument`, `invalid-index-type`, `invalid-mock-access`, `invalid-module-name`, `invalid-pathlib-with-suffix`, `invalid-todo-capitalization`, `iter-method-return-iterable`, `iteration-over-set`, `legacy-form-pytest-raises`, `line-contains-fixme`, `line-contains-hack`, `line-contains-xxx`, `list-reverse-copy`, `log-exception-outside-except-handler`, `logging-config-insecure-listen`, `logging-eager-conversion`, `logging-exc-info`, `logging-extra-attr-clash`, `logging-redundant-exc-info`, `logging-string-concat`, `logging-warn`, `long-sleep-not-forever`, `lowercase-imported-as-non-lowercase`, `lru-cache-with-maxsize-none`, `lru-cache-without-parameters`, `mako-templates`, `map-int-version-parsing`, `math-constant`, `method-receiver-default`, `mismatched-section-underline-length`, `missing-blank-line-after-last-section`, `missing-blank-line-after-summary`, `missing-copyright-notice`, `missing-dashed-underline-after-section`, `missing-new-line-after-section-name`, `missing-required-import`, `missing-return-type-class-method`, `missing-return-type-private-function`, `missing-return-type-special-method`, `missing-return-type-static-method`, `missing-return-type-undocumented-public-function`, `missing-section-name-colon`, `missing-section-underline-after-name`, `missing-space-after-todo-colon`, `missing-terminal-punctuation`, `missing-todo-author`, `missing-todo-colon`, `missing-todo-description`, `missing-trailing-period`, `missing-type-args`, `missing-type-function-argument`, `missing-type-kwargs`, `mixed-case-variable-in-class-scope`, `mixed-case-variable-in-global-scope`, `multi-line-implicit-string-concatenation`, `multi-line-summary-second-line`, `multiple-starts-ends-with`, `mutable-dataclass-default`, `mutable-fromkeys-value`, `native-literals`, `needless-else`, `never-union`, `new-line-after-last-paragraph`, `no-blank-line-after-section`, `no-blank-line-before-section`, `non-capitalized-section-name`, `non-imperative-mood`, `non-octal-permissions`, `non-pep585-annotation`, `non-pep604-annotation-optional`, `non-pep604-annotation-union`, `non-pep646-unpack`, `non-pep695-type-alias`, `non-self-return-type`, `non-unique-enums`, `none-not-at-end-of-union`, `numpy-deprecated-function`, `numpy-legacy-random`, `numpy2-deprecation`, `open-alias`, `os-chmod`, `os-error-alias`, `os-getcwd`, `os-listdir`, `os-makedirs`, `os-mkdir`, `os-path-abspath`, `os-path-basename`, `os-path-commonprefix`, `os-path-dirname`, `os-path-exists`, `os-path-expanduser`, `os-path-getatime`, `os-path-getctime`, `os-path-getmtime`, `os-path-getsize`, `os-path-isabs`, `os-path-isdir`, `os-path-isfile`, `os-path-islink`, `os-path-join`, `os-path-samefile`, `os-path-splitext`, `os-readlink`, `os-remove`, `os-rename`, `os-replace`, `os-rmdir`, `os-sep-split`, `os-stat`, `os-symlink`, `os-unlink`, `outdated-version-block`, `over-indentation`, `overindented-section`, `overindented-section-underline`, `p-print`, `pandas-nunique-constant-series-check`, `pandas-use-of-dot-at`, `pandas-use-of-dot-iat`, `pandas-use-of-dot-is-null`, `pandas-use-of-dot-ix`, `pandas-use-of-dot-not-null`, `pandas-use-of-dot-pivot-or-unstack`, `pandas-use-of-dot-read-table`, `pandas-use-of-dot-stack`, `pandas-use-of-dot-values`, `pandas-use-of-inplace-argument`, `pandas-use-of-pd-merge`, `paramiko-call`, `parenthesize-chained-operators`, `path-constructor-current-directory`, `pep484-style-positional-only-parameter`, `post-init-default`, `printf-in-get-text-func-call`, `printf-string-formatting`, `property-docstring-starts-with-verb`, `property-without-return`, `py-path`, `pytest-assert-always-false`, `pytest-assert-in-except`, `pytest-composite-assertion`, `pytest-deprecated-yield-fixture`, `pytest-duplicate-parametrize-test-cases`, `pytest-erroneous-use-fixtures-on-fixture`, `pytest-extraneous-scope-function`, `pytest-fail-without-message`, `pytest-fixture-incorrect-parentheses-style`, `pytest-fixture-param-without-value`, `pytest-fixture-positional-args`, `pytest-incorrect-mark-parentheses-style`, `pytest-incorrect-pytest-import`, `pytest-parameter-with-default-argument`, `pytest-parametrize-names-wrong-type`, `pytest-parametrize-values-wrong-type`, `pytest-raises-ambiguous-pattern`, `pytest-unittest-assertion`, `pytest-unittest-raises-assertion`, `pytest-unnecessary-asyncio-mark-on-fixture`, `pytest-use-fixtures-without-parameters`, `pytest-useless-yield-fixture`, `pytest-warns-too-broad`, `pytest-warns-without-warning`, `quadratic-list-summation`, `read-whole-file`, `readlines-in-for`, `redundant-backslash`, `redundant-bool-literal`, `redundant-final-literal`, `redundant-literal-union`, `redundant-none-literal`, `redundant-numeric-union`, `redundant-open-modes`, `reimplemented-container-builtin`, `reimplemented-operator`, `reimplemented-starmap`, `relative-imports`, `repeated-append`, `repeated-global`, `replace-stdout-stderr`, `replace-str-enum`, `replace-universal-newlines`, `return-in-try-except-finally`, `root-logger-call`, `run-process-in-async-function`, `runtime-cast-value`, `runtime-import-in-type-checking-block`, `runtime-string-union`, `self-or-cls-assignment`, `shebang-leading-whitespace`, `shebang-not-first-line`, `signature-in-docstring`, `single-item-membership-test`, `slice-copy`, `slice-to-remove-prefix-or-suffix`, `snake-case-type-alias`, `snmp-insecure-version`, `snmp-weak-cryptography`, `ssh-no-host-key-verification`, `starmap-zip`, `start-process-with-a-shell`, `start-process-with-no-shell`, `start-process-with-partial-path`, `static-join-to-f-string`, `subprocess-run-without-check`, `super-call-with-parameters`, `superfluous-else-break`, `superfluous-else-continue`, `superfluous-else-raise`, `superfluous-else-return`, `surrounding-whitespace`, `suspicious-ftp-lib-usage`, `suspicious-ftplib-import`, `suspicious-httpoxy-import`, `suspicious-mark-safe-usage`, `suspicious-mktemp-usage`, `suspicious-pickle-import`, `suspicious-pycrypto-import`, `suspicious-pyghmi-import`, `suspicious-subprocess-import`, `suspicious-telnet-usage`, `suspicious-telnetlib-import`, `suspicious-url-open-usage`, `suspicious-xml-element-tree-usage`, `suspicious-xml-etree-import`, `suspicious-xml-expat-builder-usage`, `suspicious-xml-expat-import`, `suspicious-xml-expat-reader-usage`, `suspicious-xml-mini-dom-usage`, `suspicious-xml-minidom-import`, `suspicious-xml-pull-dom-usage`, `suspicious-xml-pulldom-import`, `suspicious-xml-sax-import`, `suspicious-xml-sax-usage`, `suspicious-xmlc-element-tree-usage`, `suspicious-xmlrpc-import`, `t-suffixed-type-alias`, `timeout-error-alias`, `trio-sync-call`, `try-consider-else`, `type-alias-without-annotation`, `type-check-without-type-error`, `type-none-comparison`, `type-of-primitive`, `typing-only-first-party-import`, `typing-only-standard-library-import`, `typing-only-third-party-import`, `typing-text-str-alias`, `unaliased-collections-abc-set-import`, `uncapitalized-environment-variables`, `unconventional-import-alias`, `under-indentation`, `undocumented-magic-method`, `undocumented-public-init`, `undocumented-warn`, `unix-command-wildcard-injection`, `unnecessary-assign`, `unnecessary-assign-before-yield`, `unnecessary-builtin-import`, `unnecessary-cast-to-int`, `unnecessary-class-parentheses`, `unnecessary-default-type-args`, `unnecessary-dict-kwargs`, `unnecessary-empty-iterable-within-deque-call`, `unnecessary-encode-utf8`, `unnecessary-enumerate`, `unnecessary-future-import`, `unnecessary-if`, `unnecessary-iterable-allocation-for-first-element`, `unnecessary-key-check`, `unnecessary-list-cast`, `unnecessary-literal-union`, `unnecessary-multiline-docstring`, `unnecessary-nested-literal`, `unnecessary-range-start`, `unnecessary-regular-expression`, `unnecessary-return-none`, `unnecessary-round`, `unnecessary-spread`, `unnecessary-type-union`, `unquoted-type-alias`, `unraw-re-pattern`, `unsafe-markup-use`, `unsorted-dunder-all`, `unsorted-dunder-slots`, `unsupported-method-call-on-all`, `unused-async`, `unused-function-argument`, `unused-lambda-argument`, `unused-private-protocol`, `unused-private-type-alias`, `unused-private-type-var`, `unused-private-typed-dict`, `unused-unpacked-variable`, `useless-class-metaclass-type`, `useless-exception-statement`, `useless-finally`, `useless-if-else`, `useless-metaclass-type`, `useless-try-except`, `utf8-encoding-declaration`, `verbose-log-message`, `verbose-raise`, `wait-for-process-in-async-function`, `while-one`, `write-whole-file`, `yield-in-context-manager-in-async-generator`, `yield-in-for-loop`, `yield-in-init`, `zip-instead-of-pairwise`.

### Ruff pages: opt-in

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `ambiguous-variable-name` | ruff | stub | not reported |
| `batched-without-explicit-strict` | ruff | infinite | not reported |
| `cached-instance-method` | ruff | enum | real false positive, fixed |
|  |  | project enum base | real false positive, fixed |
| `error-suffix-on-exception-name` | checkstyle, ruff | warning | not reported |
| `function-call-in-default-argument` | ruff | newtype | real false positive, fixed |
|  |  | immutable annotation | real false positive, fixed |
|  |  | frozen dataclass | real false positive, fixed |
| `hashlib-insecure-hash-function` | dotnet-analyzers, ruff | not for security | not reported |
| `map-without-explicit-strict` | ruff | infinite | not reported |
| `method-name` | checkstyle, detekt, ktlint, pmd, ruff | override | real false positive, fixed |
| `parameter-name` | checkstyle, detekt, errorprone, pmd, ruff | override | real false positive, fixed |
| `pytest-fixture-autouse` | ruff | conftest | not reported |
| `redefined-while-unused` | ruff | annotated | not reported |
| `redundant-tuple-in-exception-handler` | ruff | starred | real false positive, fixed |
| `shared-clock-mock` | ruff | own clock | not reported |
| `strip-with-multi-characters` | ruff | unique | not reported |
| `subclass-builtin` | ruff | stub | not reported |
| `try-except-continue` | ruff | typed | not reported |
| `zip-without-explicit-strict` | ruff | infinite | not reported |

No exception found (119): `abstract-base-class-without-abstract-method`, `ambiguous-class-name`, `ambiguous-function-name`, `assert-false`, `assert-raises-exception`, `assignment-to-os-environ`, `bit-count`, `blanket-noqa`, `blanket-type-ignore`, `collapsible-if`, `continue-outside-loop`, `custom-import-order`, `default-except-not-last`, `dict-get-with-none-default`, `dot-format-in-exception`, `duplicate-handler-exception`, `ecb-mode`, `empty-method-without-abstract-decorator`, `except-with-empty-tuple`, `explicit-string-concatenation`, `f-string-docstring`, `f-string-in-exception`, `flask-debug-true`, `forward-annotation-syntax-error`, `fromisoformat-replace-z`, `future-feature-not-defined`, `get-attr-with-constant`, `hardcoded-bind-all-interfaces`, `hardcoded-password-default`, `hardcoded-password-func-arg`, `hardcoded-password-string`, `hardcoded-temp-file`, `hashlib-digest-hex`, `if-tuple`, `implicit-cwd`, `import-shadowed-by-loop-var`, `invalid-print-syntax`, `isinstance-type-none`, `local-variable-name`, `loop-variable-overrides-iterator`, `meta-class-abc-meta`, `multi-value-repeated-key-variable`, `multiple-starred-expressions`, `mutable-contextvar-default`, `no-explicit-stacklevel`, `no-slots-in-namedtuple-subclass`, `no-slots-in-str-subclass`, `no-slots-in-tuple-subclass`, `not-in-test`, `not-is-test`, `path-traversal`, `percent-format-expected-sequence`, `percent-format-invalid-format`, `percent-format-star-requires-sequence`, `percent-format-unsupported-format-character`, `print-empty-string`, `raw-string-in-exception`, `re-sub-positional-args`, `redundant-log-base`, `reuse-of-groupby-generator`, `set-attr-with-constant`, `six-py3`, `sorted-min-max`, `split-static-string`, `sql-string-formatting`, `star-arg-unpacking-after-keyword-arg`, `static-key-dict-comprehension`, `string-dot-format-extra-positional-arguments`, `subprocess-popen-with-shell-equals-true`, `subprocess-without-shell-equals-true`, `suppressible-exception`, `suspicious-insecure-hash-usage`, `suspicious-marshal-usage`, `suspicious-non-cryptographic-random-usage`, `suspicious-pickle-usage`, `sys-version-cmp-str10`, `sys-version-cmp-str3`, `sys-version-info-minor-cmp-int`, `sys-version-info0-eq3`, `sys-version-info1-cmp-int`, `sys-version-slice1`, `sys-version-slice3`, `sys-version0`, `sys-version2`, `tarfile-ignore-zeros-true`, `template-autoescape-disabled`, `tls-verification-disabled`, `true-false-comparison`, `type-name`, `undefined-local`, `undefined-local-with-import-star-usage`, `undefined-local-with-nested-import-star-usage`, `unintentional-type-annotation`, `unnecessary-call-around-sorted`, `unnecessary-dict-comprehension-for-iterable`, `unnecessary-double-cast-or-process`, `unnecessary-from-float`, `unnecessary-generator-dict`, `unnecessary-generator-list`, `unnecessary-generator-set`, `unnecessary-list-call`, `unnecessary-literal-dict`, `unnecessary-literal-set`, `unnecessary-literal-within-dict-call`, `unnecessary-literal-within-list-call`, `unnecessary-literal-within-tuple-call`, `unnecessary-map`, `unnecessary-regular-expression-compile`, `unnecessary-subscript-reversal`, `unreliable-callable-check`, `unsafe-yaml-load`, `unused-annotation`, `unused-loop-control-variable`, `useless-comparison`, `useless-contextlib-suppress`, `weak-cipher`, `weak-key-size`, `weak-tls-protocol`, `zip-dict-keys-and-values`.

## Corrections after the second review

Each narrows an exemption so that a right finding comes back, or widens one the review named. Every probe is a fixture case.

- `nested-min-max`: calls with the same `key` merge; only another `key`, or a `default`, keeps them apart.
- `consider-using-with`: the later `with` must be reached from the `open` on every path, with only plain statements between them (names and literals assigned, `pass`, a docstring, `global`). A call, an `await` or a `raise` between them is reported. A keyword argument with the name of the variable is no read.
- `method-cache-max-size-none`: only the nearest class decides whether the method is of an enum.
- `function-redefined`: a second `def _()` is silent only with a decorator.
- `unused-import`: a `# type:` comment counts only when it parses as a type or a function signature.
- `import-private-name`: unchanged. The Ruff page documents that an import used only in annotations is ignored, inside `TYPE_CHECKING` or not.
- `override`, `overload`, `dataclass`, `NewType`, the immutable annotations, `TYPE_CHECKING` and FastAPI `Path` are read through the imports of the file.
- `possibly-used-before-assignment`: a first body that sets its own test to the constant that makes the second one false leaves nothing to report.
- `unnecessary-lambda`: the variable of a comprehension around the lambda is exempt, as that of a `for` is.
- `inconsistent-return-statements`: a parser held in a class attribute and a sub-parser from `add_parser` end the process too. A sub-parser stored on `self` is not followed.

## Corrections after the comparison

Decided by the coordinator of #1415. Every probe is a fixture case.

- `function-call-in-default-argument`: a call whose answer changes, in the default or in its arguments, is always reported: all of `random`, `numpy.random`, `secrets`, `tempfile`, `subprocess` and `glob`; the clocks of `time`, `datetime` and `django.utils.timezone`; the time and random UUIDs; calls that read the process, the environment, the file system, the user or the host; the built-ins `input`, `open` and `next`; and, on a value that the file shows to be a path, the methods that read the file system, or `resolve`, `absolute` and `expanduser` on one not built from `__file__`. A function not on the list is silent with such an annotation. An annotation exempts a call only for `int`, `float`, `complex`, `bool`, `str`, `bytes`, `Path`, `frozenset`, and `tuple`, `Optional` and unions made only of those.
- Both call-in-default rules: a `NewType` or a frozen dataclass is exempt only when every argument is a literal or the name of a constant (written in capitals). `frozen=True` is read from the `dataclass` decorator itself.
- `quoted-type-alias`: only a subscript of a name from another library, or of a class of the file that is not generic, keeps its quotes. An attribute of a module that is imported when the line runs does not.
- `fast-api-unused-path-parameter`: `alias` is read as a keyword argument of the call.
- What a name means is read from the imports of the scope that binds it. An import with a fallback in `except ImportError` counts as the name it imports.
- `consider-using-with`: unpacking between `open` and `with` can raise.
- `inconsistent-return-statements`: a parser attribute that is also assigned as one of several targets is not a parser.
- `private-member-access`: in an operator method, a private member of what an operand holds (`self.box._size`) is reported. Elsewhere the rule reads only the member after a name, as before.
- `@override` in a class without a base class exempts nothing.
- `possibly-used-before-assignment`: a `not` test is read from its node, so a variable such as `notes` is not misread.
- `nested-min-max`: the outer call is reported when something follows it.
- `unused-import`: the quoted value of a `TypeAlias` uses the names in it.

## Still reported, or not followed

- A script whose first line runs `uv` with other options before `run`, such as `#!/usr/bin/env -S uv --quiet run --script`, is still reported.
- A sub-parser stored on `self` is not followed.
- A parser made by `add_parser` of sub-parsers that were given their own `parser_class` is not told apart from a plain one.
- A parser and its sub-parsers built in one chain, `ArgumentParser().add_subparsers()`, are not followed.

## From the early corpus run

- `invalid-module-name`: a numbered migration, digits, `_` and a name in a `migrations` directory, is loaded by that name and is not reported.

## For the owner: matters of taste

Nothing here changed. Each would only make a rule quieter.

| rule | exception | recommendation |
|---|---|---|
| `attribute-defined-outside-init` | a mixin class sets attributes its host defines | keep: the class name is a convention and the file does not show the host |
| `bad-dunder-name` | protocols of libraries, such as `__rich_repr__` or `__get_pydantic_core_schema__` | keep: a list of library names never ends; a configured list of names would serve |
| `logging-f-string` | an f-string message that also has `%` arguments | keep: the f-string is still built when the level is off |
| `logging-string-format` | `format` with a format spec | keep: `%` formatting can write most specs |
| `method-hidden` | a method decorated by an unknown decorator that may be property-like | keep: an exemption for every unknown decorator silences the rule for decorated methods |
| `unused-argument` | callback parameters named `cb_` or `_cb` | keep: a leading underscore already says unused |
| `unused-local-variable` | names such as `unused_x` or `dummy`; an annotated name read only by a comprehension variable | keep: `_` is the convention Ward reads |
| `unused-import` | an import under `TYPE_CHECKING` that nothing names; `import x as _` | keep: the import does nothing |
| `todo-comment` | a tag inside commented-out code | keep: the tag is still in the file |
| `single-line-implicit-string-concatenation` | a raw literal next to a plain one | keep |
| `line-length` | a line that is one long URL, or ends in a tool pragma | allow the URL-only line in a later release; keep the pragma |
| `module-import-not-at-top-of-file` | imports after an `if` or `with` block | keep |
| `hidden-field` | a name assigned in a module-level `except` handler | keep |
| `doc-line-too-long` | a documentation line that ends in a URL or a tool pragma | as `line-length`: decide both together |
| `implicit-class-var-in-dataclass` | a dummy name such as `_cache` | keep: the value is still shared by every instance |
| `incorrectly-parenthesized-tuple-in-subscript` | a subscript inside an annotation | keep: the style choice reads the same there |
| `missing-f-string-syntax` | a format specifier no standard type accepts | keep: a class may define its own `__format__` |
| `multiple-with-statements` | cancel scopes of `trio` and `anyio` that stand alone by intent | keep: a list of library names never ends |
| `fast-api-unused-path-parameter` | every path parameter that is no identifier | keep: without an `alias` nothing shows that the value arrives |
| `quoted-type-alias` | a subscript of a built-in type, `"list[str]"`, in a PEP 613 alias | keep: the built-in exists and can be subscripted when the line runs |

## What the fixes change on the Python corpora

The corpora were not run; the reports are rewritten once at the end of the release. Judged by the code, against `origin/0.14.1`:

- most fixes add an exemption to the rule they name, so that rule can only lose findings;
- `possibly-used-before-assignment` can also gain findings: a test counts as repeated only when nothing it reads is reassigned between the two `if` statements, the reassignment inside the first body included;
- `typing.assert_never` and `typing_extensions.assert_never` now end a path in the flow graphs, which every flow rule reads. A rule that needed a path through such a call loses that finding, and a rule that reports what no path reaches could gain one;
- the names a `# type:` comment writes now count as uses for `unused-import`.

The fixes from the Ruff pages only lose findings, each on the shape its exception names. `method-name`, `parameter-name`, `assert`, `cached-instance-method` and the two call-in-default rules moved from a generic check to their own, which matches as before apart from that exception; this is judged by the code and the fixtures.

No fix reads anything new from another file, so no cache key changes. A frozen dataclass or a `NewType` of another file is therefore still reported as a default.

The exemptions that ask what a name means (a parser, a `NoReturn` function, an enum base, a generator, a callable, a class with its own `split`) resolve it in the scope that binds it, and read its bindings in order where the answer depends on it. What another file says is not read, so these are still reported:

- an argument parser that a function gets as a parameter, or that another file builds;
- a `NoReturn` function or method of another file, a method inherited from a class of another file included;
- an enum whose project base class is declared in another file.

## The rules of `w141-fp-intent`

After the merge of that branch the three `manual-*` rules pass the probes of their pages, and a member reached by `getattr` with its name in a string is not reported by `unused-function`, `unused-method` or `unused-attribute`.

## Reviewed after the wider network access

Read from the pages of Checkstyle, detekt, PMD, Biome and the .NET quality rules. Exceptions that Python code can have, and were reported, are now accepted; each is a fixture case.

| rule | documented exception |
|---|---|
| `trailing-comment` | a comment after a line that only closes brackets (Checkstyle's default `format`) |
| `one-statement-per-line` | a `;` with no statement after it |
| `abbreviation-as-word-in-name` | the name of an `@override` method |
| `missing-javadoc-method` | an `@override` method |

No change: `parameter-assignment`, `hex-literal-case`, `line-ending`, `no-code-in-file`, `numerical-prefixes-infixes-suffixes-character-case`, `newline-at-end-of-file`, `unnecessary-parentheses` (the multi-line forms Python needs are already accepted), `illegal-import`, `function-length`, `avoid-inline-conditionals`, `catch-parameter-name`, `method-count`, `nested-for-depth`, `nested-if-depth`, `nested-try-depth`, `regexp-singleline`, `static-variable-name`, `lambda-parameter-name`, `missing-javadoc-type`, `constant-name`, `member-name`, `overload-methods-declaration-order`, `multiple-string-literals`, `n-path-complexity`, `empty-if-block`, `empty-else-block`, and the taint rules with a .NET counterpart, whose only exception is validated or trusted input.

Matters of taste from these pages, unchanged:

| rule | exception | recommendation |
|---|---|---|
| `empty-catch-block` | a comment inside the handler, or a bound name `_`, `ignore…` or `expected…` (Checkstyle `EmptyCatchBlock`, detekt `EmptyCatchBlock`, PMD `EmptyCatchBlock`) | owner decides: for this release an empty handler with only a comment stays reported |
| `swallowed-exception` | a bound name `_`, `ignore…` or `expected…` (detekt `SwallowedException`) | keep, for the same reason: the name does not make the error handled |
| `variable-declaration-usage-distance` | a name annotated `Final` (Checkstyle `VariableDeclarationUsageDistance`, `ignoreFinal`) | keep: in Python the declaration can still move to its use |
| `missing-switch-default` | Checkstyle leaves out `switch` statements with patterns, which the Java compiler checks for exhaustiveness | keep: Python checks no `match` |
| `abbreviation-as-word-in-name` | Checkstyle's default allows up to four capitals in a row; Ward allows one | a limit, not an exception |

Where a rule has several counterparts, the pages of the others (ktlint, SwiftLint, Error Prone, ESLint) were not all read.

Speed, on a generated file of 12,900 lines: the check of each of `inconsistent-return-statements`, `function-call-in-default-argument`, `unnecessary-lambda`, `function-call-in-dataclass-default-argument`, `cached-instance-method`, `method-cache-max-size-none` and `useless-parent-delegation`, timed alone on the parsed tree, takes under 0.06 s, about three times its time on 4,000 lines. The other changed rules were last measured before these corrections.

## Not reviewed

- `cleartext-transport`: its counterpart is Android Lint, whose page this network does not reach.
- `naming`: its counterpart is ESLint, whose site is not allowed.

## The rules left out, compared with their counterparts (2026-12-31)

Only documentation was read, and for the security rules only the inputs AGENTS.md allows. The built binary ran each case with the rule selected.

| rule | source | exception | verdict |
|---|---|---|---|
| `cleartext-transport` | Android Lint InsecureBaseConfiguration | none; the check reads an Android XML file | none |
| `naming` | ESLint camelcase | leading and trailing underscores, `ALL_CAPS` constants, names that are only called or imported | handled |
