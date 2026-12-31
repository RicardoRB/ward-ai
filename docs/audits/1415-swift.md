# Audit: documented exceptions of the Swift rules (#1415)

## Sources

Read: the documentation pages of the counterparts that this network reaches: realm.github.io (SwiftLint),
checkstyle.org, detekt.dev, pmd.github.io (rules and copy-paste detection), docs.astral.sh (Ruff), eslint.org,
typescript-eslint.io, biomejs.dev and learn.microsoft.com. Only descriptions, options, default configuration and
examples were read. No code or test of a counterpart was read, no tool was installed and no parity run was made.

Not reachable, and nothing was filled in from memory: pylint, Error Prone, ktlint, Periphery, SpotBugs, Android Lint,
vulture and jscpd. `assign-only-property`, `redundant-protocol`, `redundant-public-accessibility` and
`cleartext-transport` have no other counterpart and are **not reviewed**. A rule with a second, reachable counterpart
was reviewed from that one only.

Thresholds (`max-*`, `min-*`) are configuration, not exceptions, and are not listed.

## Method

Each exception got a small file of its own, written in Ward's words, and the built `ward` of the 0.14.1 branch checked
it with that rule alone. The verdicts:

- **covered**: the `passing` fixture already holds it.
- **not reported**: Ward is already right, but the fixture holds no such case.
- **real false positive**: Ward reports code where the report is wrong. These are fixed in this branch, except those under
  "Still reported, and known limits".
- **taste**: the exception only makes the rule quieter. The rule does not change; see the owner's table.
- **right finding**: the probe went past the exception, and what Ward reports is a true defect of the rule's kind.
- **known limit**, **not fixed**, **outside**: see below.

| verdict | rows |
|---|---|
| not reported | 238 |
| covered | 221 |
| real false positive | 155 |
| taste | 149 |
| right finding | 19 |
| none found | 15 |
| outside: parser | 7 |
| not reviewed | 4 |
| not fixed | 1 |
| known limit | 1 |

118 rules have at least one real false positive.

Where a reason is that the other form would not compile, it comes from knowledge of the language: no Swift compiler
is available here.

Three findings of the probes are not fixed as exceptions of a rule:

- `sql-string-formatting` reports `execute` of a text that is not SQL, with low certainty, which never fails a gate.
  Telling SQL from other text needs a match on literal text (#1032), so this stays.
- `html-injection` still reports text escaped by a hand-written chain of replacements: the engine cannot prove that a
  chain is complete (ADR 0001, mechanism 4).
- An image that is built in a property and labelled where it is used is still reported.

## Reviewed rules

### standard and strict

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `abbreviation-as-word-in-name` | checkstyle | allowed-abbreviation list (empty default) | taste |
|  |  | static members ignored (`static`) | not reported |
|  |  | `class func` member (static in the wide sense) | taste |
|  |  | final/constant fields ignored by default | taste |
|  |  | overridden members ignored | **real false positive** |
|  |  | `_` separates words (MAX_RETRY_COUNT) | not reported |
| `accessibility-trait-for-button` | swiftlint | Button / Link views | covered |
|  |  | `accessibilityAddTraits(.isButton)` after the tap | covered |
|  |  | `.isLink` / trait array after the tap | not reported |
|  |  | old form `.accessibility(addTraits:)` | **real false positive** |
|  |  | trait applied before the tap in the chain | **real false positive** |
|  |  | `count: 2` tap needs no trait | taste |
|  |  | tappable stack combined into one element + trait | not reported |
|  |  | `TapGesture` via gesture modifiers, with trait or count 2 (Ward checks no gesture form) | not reported |
| `annotation-location` | checkstyle | single bare annotation on the declaration's line | covered |
|  |  | one parameterized annotation on the line is NOT allowed by default | right finding |
|  |  | local variables out of scope | not reported |
|  |  | annotation after a modifier ignored (rule silent, but Ward's parser rejects it, see notes) | not reported |
|  |  | near: annotation text inside a multiline string or block comment | **real false positive** |
| `anonymous-argument-in-multiline-closure` | swiftlint | single-line $0, named multiline, nested single-line | covered |
| `assign-only-property` | periphery | not reviewed (documentation unreachable) | not reviewed |
| `avoid-inline-conditionals` | checkstyle, eslint, biome | none found |  |
| `balanced-xctest-lifecycle` | swiftlint | either throwing/non-throwing variant pairs | not reported |
|  |  | struct / class without XCTestCase | covered |
|  |  | similar name setUpAll… | not reported |
|  |  | class setUp + class tearDown | not reported |
|  |  | only class setUp (near variant) | right finding |
| `blanket-disable-command` | swiftlint | `:next`/`:this`/`:previous`; re-enabled | covered |
|  |  | file-wide rules allowed by default (`file_length` etc.) | taste |
| `block-based-kvo` | swiftlint | block `observe` | covered |
|  |  | (near) `addObserver(_:forKeyPath:)` with a run-time string key | **real false positive** |
|  |  | NotificationCenter `addObserver` | not reported |
| `boolean-expression-complexity` | checkstyle | `&` `\|` `^` (bit/non-boolean use) | not reported |
|  |  | operators inside a call argument / closure | not reported |
| `capture-variable` | swiftlint | `let` global/instance/static, `self`, renamed `x = expr` | not reported |
|  |  | global `let` captured | covered |
|  |  | `lazy var` | covered |
|  |  | implicitly unwrapped `var` assigned once later | taste |
| `catch-parameter-name` | checkstyle | short names e / ex / t | not reported |
|  |  | `_` unnamed parameter | not reported |
| `class-delegate-protocol` | swiftlint | `AnyObject`, `class` | covered |
|  |  | `@objc` protocol; `AnyObject` in a composition | not reported |
|  |  | `NSObjectProtocol`, `Actor`, `where Self: AnyObject/NSObjectProtocol`, superclass constraint | **real false positive** |
|  |  | inherits another delegate protocol | **real false positive** |
| `class-type-parameter-name` | checkstyle | none found (only the name pattern) |  |
| `cleartext-transport` | android-lint (unreachable) | not reviewed (android-lint page unreachable) | not reviewed |
| `closure-body-length` | swiftlint | comment and blank lines not counted | taste |
|  |  | braces/header not counted (29 body lines reported as 31) | taste |
| `closure-parameter-position` | swiftlint | parameters on the brace line | covered |
|  |  | capture list, typed/return-typed, argument-label, immediately-applied closure | not reported |
| `comma-inheritance` | swiftlint | typealias / generic `&` | covered / not reported |
|  |  | where clause, some/any P & Q | not reported |
| `command-injection` | dotnet-analyzers (CA3006) | number conversion validates | covered |
|  |  | validated against a list (guard contains / ==) | **real false positive** |
|  |  | value picked from a fixed table or enum raw value | **real false positive** |
|  |  | switch maps to literals | not reported |
|  |  | excluded symbols/types (config) | taste |
| `comment-spacing` | swiftlint | `///`, slash banners, `/* */` | covered |
|  |  | `//:` playground prose | **real false positive** |
|  |  | near: `//#-hidden-code` playground marker | **real false positive** |
| `commented-out-code` | ruff | task tags | covered |
|  |  | prose that resembles code (known problem) | covered |
| `compiler-protocol-init` | swiftlint | labelled call with a variable / `Set(array)` | covered |
| `computed-accessors-order` | swiftlint | get-only, protocol {set get}, nested, subscript, mutating/nonmutating, comment | not reported |
| `conditional-returns-on-newline` | swiftlint | return on own line | covered |
|  |  | `else { return }` on the line after `guard`; `return` in a comment; `returnKeyType` | not reported |
|  |  | `if_only` option | taste |
| `constant-name` | checkstyle | serialVersionUID and similar names | not reported |
|  |  | private names may start with an underscore | taste |
|  |  | non-const top-level properties use another pattern (Ward checks static only) | not reported |
| `constructors-declaration-grouping` | checkstyle | comments between initializers | covered |
|  |  | (near) `#if` block holding only an initializer, between initializers | **real false positive** |
|  |  | order by parameter count (option, off) | not reported |
| `contains-over-filter-count` | swiftlint | `> 1`, `== 1`, `!= 1`, `> 01` | not reported |
|  |  | unlabelled string/predicate filter | not reported |
| `contains-over-filter-is-empty` | swiftlint | count compared with a number | not reported |
|  |  | contains already used | covered |
| `contains-over-first-not-nil` | swiftlint | `first` without nil comparison | covered |
|  |  | (near) comparison with another value, optional chain | not reported |
| `contains-over-range-nil-comparison` | swiftlint | `range(of:)` not compared | covered |
|  |  | `range(of:options:)` | not reported |
| `control-statement` | swiftlint | unparenthesised; tuple switch; comments/strings | covered |
|  |  | parentheses that only open the condition `(a) && (b)` | not reported |
|  |  | parentheses required around a trailing closure in the condition | **real false positive** |
| `convenience-type` | swiftlint | superclass, instance member, empty, actor | covered / not reported |
|  |  | class with @objc static/class members, @objcMembers class | **real false positive** |
|  |  | `class @objc let` order | outside: parser |
| `cookie-missing-secure` | dotnet-analyzers (CA5382, CA5383) | secure set later on the cookie | **real false positive** |
|  |  | secure by app-wide cookie policy / no sensitive data | taste |
| `custom-import-order` | swiftlint | order ignores letter case | taste |
|  |  | @testable imports form their own group | not reported |
|  |  | comment above, extra spaces after import | not reported |
|  |  | conditional-compilation branches sorted apart | covered |
|  |  | submodule or kind import (near: import struct/class/func X) | **real false positive** |
|  |  | blank-line separated groups sorted apart (off by default in eslint) | taste |
| `cyclomatic-complexity` | detekt, pmd, checkstyle, eslint, swiftlint, ruff, pylint (unreachable) | switch `fallthrough` cases not counted (swiftlint) | taste |
|  |  | nested functions/closures measured apart (swiftlint) | not reported |
|  |  | case statements ignorable / switch as one point (options, off) | taste |
|  |  | class total report (pmd) | not reported |
| `default-comes-last` | checkstyle, eslint, biome | default last / only default | covered |
|  |  | `@unknown default` last | not reported |
|  |  | default sharing with a case (Swift: `fallthrough`); option | right finding |
| `deployment-target` | swiftlint | version above target (#available) | covered |
|  |  | @available of other platforms / extensions / swift | not reported (rule inert until a target option is set) |
|  |  | #unavailable, deprecated:/obsoleted: | not reported |
| `direct-return` | swiftlint | other value returned, mutated, statement between, closure | covered / not reported |
| `discarded-notification-center-observer` | swiftlint | token stored in let / property | covered |
|  |  | explicit `return` of the token | not reported |
|  |  | implicit return of a single-expression func / getter / if branch | **real false positive** |
|  |  | implicit return of a `map` closure | **real false positive** |
|  |  | appended, subscript-assigned, passed as argument, array literal | not reported |
|  |  | `return` inside a trailing closure | not reported |
| `discouraged-assert` | swiftlint | assert(true), compound condition, XCTAssert | not reported |
| `discouraged-default-parameter` | swiftlint | public func, public extension, private, fileprivate, nested func, no default | covered |
|  |  | open, public init, extension with public func, members of private type/extension | not reported |
|  |  | disallowed_access_levels option | taste |
| `discouraged-direct-init` | swiftlint | `.current`, `.main`, inits with arguments | covered |
|  |  | `.init(path:)` / `.init(identifier:)` / `NSError.init(…)` | not reported |
| `discouraged-none-name` | swiftlint | `_none`, `none_`, instance `let none` | not reported |
|  |  | `case none(T)` with associated value | **real false positive** |
| `discouraged-object-literal` | swiftlint | image/color built from variables or interpolation | covered / not reported |
| `discouraged-optional-boolean` | swiftlint | `Bool` defaults, `[Bool]`, computed `Bool` | not reported |
|  |  | near: override of a `Bool?` property or parameter | **real false positive** |
|  |  | near: override returning `Bool?` (may narrow) | right finding |
| `discouraged-optional-collection` | swiftlint | non-optional collections | covered |
| `duplicate-conditions` | swiftlint | separate `if` statements | not reported |
|  |  | different condition sets; `where` differs | covered |
|  |  | different `if let` / `if case` bindings; nested | not reported |
|  |  | near variant: same side-effecting call twice (`pop()`, `random()`) | taste |
| `duplicate-enum-cases` | swiftlint | same name in two enums, different names | covered |
|  |  | same case in #if branches / separate #if | not reported |
| `duplicate-imports` | swiftlint | different modules; `@testable` other module | covered |
|  |  | `A.B`/`A.C`; `#if` branches; `@_implementationOnly`; comments; `@testable import struct` | not reported |
|  |  | module plus explicit submodule (`CoreImage.CIFilterBuiltins`) | **real false positive** |
| `duplicated-key-in-dictionary-literal` | swiftlint | different keys; `UUID()` keys | covered |
|  |  | `#line` keys on different lines | not reported |
| `dynamic-inline` | swiftlint | only one of the two, or inline(never) | not reported |
| `ecb-mode` | ruff | none found |  |
| `empty-block` | detekt, pmd, checkstyle, ktlint (unreachable), eslint, biome | empty override function (detekt) | not reported |
|  |  | block holding only a comment (eslint, biome; pmd option off) | taste |
|  |  | loop whose condition does the work | taste |
|  |  | (near) `defer {}`, `switch` with `break` arms | not reported |
| `empty-catch-block` | detekt, pmd, checkstyle | block holding a comment (owner decision: not for no-empty-block; here allowed) | covered |
|  |  | parameter named ignored/expected/_ (detekt, pmd) | taste |
|  |  | comment/name regex options | taste |
| `empty-collection-literal` | swiftlint | assignment of an empty literal, isEmpty | not reported |
|  |  | near: literal-convertible type with no isEmpty | **real false positive** |
| `empty-enum-arguments` | swiftlint | bindings, tuples, expression patterns, ==, default | not reported |
|  |  | `case (let f as () -> T)?` | outside: parser |
| `empty-parameters` | swiftlint | `() -> Void` | covered |
|  |  | `throws -> Void` forms | not reported |
| `empty-string` | swiftlint | `==""` inside a multi-line string | not reported |
|  |  | (near) `case ""` | not reported |
| `empty-xctest-method` | swiftlint | class that is no XCTestCase/QuickSpec | **real false positive** |
|  |  | setUp/parameters/static/private | not reported |
| `enum-case-associated-values-count` | swiftlint | none found (threshold only) |  |
| `executable-statement-count` | eslint | statements of a nested function or closure not counted | covered |
|  |  | top-level functions ignored (option off by default) | right finding |
| `explicit-enum-raw-value` | swiftlint | enum with no raw type (protocols only), associated values | not reported |
|  |  | all values written | covered |
| `explicit-init` | swiftlint | super.init, self.init, String.init ref, type.init | covered |
|  |  | `$0.init(1)` on a metatype | **real false positive** |
|  |  | other metatype values: `t.init()`, `classes[0].init()`, `type(of:x).init()` (near) | **real false positive** |
|  |  | bare .init (include_bare_init off) | not reported |
| `explicit-initialization` | pmd, checkstyle | non-default value; `let` | covered |
|  |  | `lazy var x: T? = nil` | not reported |
|  |  | `onlyObjectReferences` option | taste |
| `fallthrough` | swiftlint | several patterns in one case | not reported |
| `fatal-error-message` | swiftlint | message from a variable; `obj.fatalError()` | not reported |
| `file-length` | checkstyle, eslint, swiftlint, pylint (unreachable), biome | comment-only lines not counted (swiftlint, eslint options, off) | taste |
|  |  | blank lines not counted (eslint option, off) | taste |
|  |  | final newline not a line (eslint) | covered |
| `file-name` | swiftlint | `main.swift`, `LinuxMain.swift`, `+` suffix | not reported |
|  |  | `Outer.Inner.swift` declaring `Inner` in `extension Outer` | **real false positive** |
|  |  | unqualified nested name (`Inner.swift`) | taste |
| `file-name-no-space` | swiftlint | excluded option | taste |
| `file-types-order` | swiftlint | supporting, main, extension, preview order | covered |
|  |  | full ordering with library provider; extensions only | not reported |
|  |  | member order inside the main type (not this rule) | not reported |
| `final-test-case` | swiftlint | final / open class | covered |
|  |  | other parent class, struct | covered |
| `first-where` | swiftlint | filter with predicate string or NSPredicate | not reported |
|  |  | first taken after another call, or filter not last | not reported |
| `flatmap-over-map-reduce` | swiftlint | `map` then numeric `reduce` | covered |
| `for-where` | swiftlint | if let, else, &&, extra statements | covered |
|  |  | if var, else-if, comma, if case | not reported |
|  |  | allow_for_as_filter (off by default) | not reported |
|  |  | `if #available` in loop (near) | **real false positive** |
| `force-cast` | swiftlint | `as?` | covered |
| `force-try` | swiftlint | do/catch | covered |
| `force-unwrapping` | swiftlint | `as!` | covered |
|  |  | `try!`, IUO types, `!=`/`!x`, interpolation | not reported |
|  |  | literal argument: `URL(string:)`, `UIImage(named:)`, `Data(hexString:)` … (default list) | taste |
| `function-default-parameter-at-end` | swiftlint | trailing closures, default last | covered / not reported |
|  |  | override / override init keeps the parent order | **real false positive** |
|  |  | leading `isolation: isolated … = #isolation` | taste |
| `function-name-whitespace` | swiftlint | operator declarations with a space | covered |
|  |  | comments between name, generics and `(`; multi-line generics | not reported |
|  |  | `generic_spacing` option | taste |
| `google-method-name` | checkstyle | overridden methods ignored | **real false positive** |
|  |  | test methods may use `_` segments | taste |
|  |  | `_` between digits (release2_4_1) | taste |
|  |  | two-character minimum (would be stricter) | taste |
| `google-non-constant-field-name` | checkstyle | static fields skipped | covered |
|  |  | protocol (interface) fields skipped | not reported |
|  |  | underscore between two digits allowed | **real false positive** |
| `google-right-curly` | checkstyle | `} else` on the same line | covered |
|  |  | `repeat {}` then `while` on next line (page: only else/catch/finally) | not reported |
|  |  | `guard` with `else` after a multi-line condition | covered |
|  |  | (near) comment after `}`, `else` on next line | right finding |
| `hex-literal-case` | checkstyle | upper-case digits | covered |
|  |  | lower-case prefix, `p` exponent with upper-case digits | not reported |
| `hidden-field` | typescript-eslint, checkstyle, eslint (pylint unreachable) | initializer parameter (ignoreConstructorParameter) | covered |
|  |  | allow list / ignoreFormat (empty) | taste |
|  |  | requirement/function-type parameter names (ignoreAbstractMethods, type-value shadow) | not reported |
|  |  | setter-style method parameter (ignoreSetter off by default) | right finding |
|  |  | near: local in instance method named like a `static` property | **real false positive** |
| `html-injection` | dotnet-analyzers | value HTML-encoded before the sink | **real false positive** |
|  |  | value checked against a known safe set | **real false positive** |
|  |  | numeric conversion (safe characters) | covered |
| `ibinspectable-in-extension` | swiftlint | property in a class body | covered |
|  |  | near: class nested inside an extension | **real false positive** |
| `identical-operands` | swiftlint | different members, calls, literals, type arguments | not reported |
| `illegal-import` | pmd, checkstyle, eslint, biome, detekt | allowed-import list (no default entries) | taste |
|  |  | near: `_Differentiation`, which has no public name | **real false positive** |
| `implicit-getter` | swiftlint | get+set, implicit, mutating get, protocol | covered |
|  |  | _modify, @inline get, get async/throws, subscript | not reported |
|  |  | get beside an `init` accessor | outside: parser |
| `implicit-optional-initialization` | swiftlint | property-wrapper attribute | covered |
|  |  | computed/closure-initialised var; `let`; non-nil value | not reported |
|  |  | `lazy var x: T? = nil` (initializer is mandatory) | **real false positive** |
|  |  | `style` option | taste |
| `implicit-return` | swiftlint, ruff | multi-statement, do/catch, init return | covered |
|  |  | bare `return` in a Void func/closure (near) | **real false positive** |
|  |  | ruff RET503: no exceptions (opposite rule) |  |
| `implicitly-unwrapped-optional` | swiftlint | `@IBOutlet` (default mode exempts it) | taste |
| `inclusive-language` | swiftlint | allowList, mastercard | covered |
|  |  | chargeMasterCard / masterCard in names | not reported |
| `incompatible-concurrency-annotation` | swiftlint | Sendable types, internal, @preconcurrency, plain closure | covered |
|  |  | custom global actor, Equatable generics, @preconcurrency variants | not reported |
|  |  | private @MainActor … (modifier before attribute) | outside: parser |
|  |  | public member of an internal/private type (near variant) | **real false positive** |
| `insecure-cookie` | dotnet-analyzers | near: isSecure false on something that is no cookie | **real false positive** |
|  |  | global setting already protects cookies (no Swift form); non-sensitive cookie | taste |
| `invalid-swiftlint-command` | swiftlint | `disable`/`enable` with `:next`/`:this`/`:previous` | not reported |
|  |  | (near) prose comment containing `swiftlint:` | **real false positive** |
| `invisible-character` | swiftlint | emoji joiner sequences | not reported |
|  |  | only string literals checked (swiftlint) | taste |
| `is-disjoint` | swiftlint | `intersection` without `isEmpty` | not reported |
|  |  | (near) `CGRect.intersection(_:).isEmpty` (no `isDisjoint`) | **real false positive** |
| `javadoc-method` | checkstyle | `override` methods need no tags (checkstyle) | taste |
|  |  | (near) `-> Void` / `-> ()` / `-> Never` asked for `- Returns:` | **real false positive** |
|  |  | (near) unnamed `_` parameter asked for `- Parameter _:` | **real false positive** |
|  |  | (near) `throws(Never)` asked for `- Throws:` | **real false positive** |
|  |  | `Throws` tag only on opt-in (checkstyle `validateThrows` off) | taste |
|  |  | undocumented function (other rule) | covered |
| `joined-default-parameter` | swiftlint | no argument / other separator | covered |
|  |  | variable separator | not reported |
| `lambda-body-length` | checkstyle | none found |  |
| `lambda-parameter-name` | checkstyle, detekt | bare underscore | not reported |
|  |  | default pattern also allows one lowercase letter then uppercase | taste |
| `large-tuple` | swiftlint | two elements; enum associated values | covered |
|  |  | function types, closure parameters, generic types, async/throws | not reported |
|  |  | `Regex<(…)>` (`ignore_regex`, default off) | taste |
| `last-where` | swiftlint | `$0.last` inside the filter, `.suffix(2)).last`, string filter | not reported |
| `left-curly` | checkstyle | enum braces ignored (option) | not reported |
|  |  | (near) `{` of an array-element closure / after multi-line `if` | right finding |
| `legacy-cggeometry-functions` | swiftlint | CGRect members and methods | covered |
| `legacy-constant` | swiftlint | `.pi`, `.zero`, `.null` | covered |
| `legacy-constructor` | swiftlint | modern initializers | covered |
| `legacy-hashing` | swiftlint | top-level or static hashValue | **real false positive** |
|  |  | hashValue of a type other than Int | **real false positive** |
|  |  | hash(into:) | covered |
| `legacy-multiple` | swiftlint | `% constant == 5`, `(x % 3) + 2` | not reported |
| `legacy-nsgeometry-functions` | swiftlint | property/method forms | covered |
| `legacy-random` | swiftlint | type.random(in:) | covered |
| `legacy-swiftui-aspect-ratio` | swiftlint | with ratio, variable/ternary mode, custom type | not reported |
| `legacy-uigraphics-function` | swiftlint | UIGraphicsImageRenderer | covered |
| `let-var-whitespace` | swiftlint | adjacent let/var; computed; `#if`; attributes; `#warning` at file level | covered |
|  |  | other page forms with their blank lines; multi-line expression | not reported |
|  |  | `#warning` / `#error` inside a type body (syntax error) | outside: parser |
| `line-ending` | checkstyle | CRLF/CR selectable, per extension | taste (no Ward option) |
| `line-length` | detekt, checkstyle, eslint, swiftlint, ruff (ktlint, pylint unreachable) | import lines | not reported |
|  |  | `@testable import` / `public import` (detekt excludes imports) | taste |
|  |  | package lines (no such Swift statement) | not reported |
|  |  | URL lines | covered |
|  |  | raw strings (detekt excludeRawStrings) | taste |
|  |  | single word without spaces (ruff) | taste |
|  |  | #colorLiteral counted as one char (swiftlint) | taste |
|  |  | ignore-comments/strings/urls options (off by default) | taste |
| `local-doc-comment` | swiftlint | plain comment in a function | covered |
|  |  | doc comment on a global / member (with URL) | covered |
|  |  | near variant: empty block comment `/**/` in a body | **real false positive** |
| `local-final-variable-name` | checkstyle | bare underscore | not reported |
|  |  | default pattern also allows one lowercase letter then uppercase | taste |
| `local-variable-name` | pmd, checkstyle, ruff | `_` allowed by default pattern (checkstyle) | **real false positive** |
|  |  | one-letter loop variable (option) | not reported |
|  |  | (near) `var _count` wrapper, static member of a local type | taste |
| `lower-acl-than-parent` | swiftlint | public in public, implicit/internal parent, fileprivate in private | covered |
|  |  | open, extension and nested-in-extension forms, private class members | not reported |
| `mark` | swiftlint | BOOKMARK, Mark text, MARK: variants, block comment | not reported |
| `method-count` | checkstyle | methods of nested types not counted | covered |
|  |  | (near) local functions inside a method counted (cf. anonymous-class methods excluded) | **real false positive** |
|  |  | per-access-level limits (thresholds) | not reported |
| `method-length` | detekt, checkstyle, eslint, swiftlint, biome | comments/blank lines not counted (swiftlint; off elsewhere) | taste |
|  |  | IIFE / allow options | taste |
| `missing-javadoc-method` | detekt, pmd, checkstyle, swiftlint (errorprone unreachable) | override methods | covered |
|  |  | members of inheriting types / witnesses | covered |
|  |  | non-public and deinit | covered |
|  |  | accessors, name regex, minLineCount (off by default) | taste |
|  |  | public member of internal type (swiftlint default reports) | right finding |
|  |  | public member of `public extension` | right finding |
| `missing-javadoc-type` | checkstyle, detekt | non-public types exempt | covered |
|  |  | nested public types are searched | right finding |
|  |  | types with a Generated annotation (no Swift form) | not reported |
| `modifier-order` | detekt, pmd, checkstyle, ktlint (unreachable), swiftlint | `override` before the access level (swiftlint default order) | taste |
|  |  | annotations before modifiers | not reported |
|  |  | `public private(set) weak` | not reported |
| `multiline-call-arguments` | swiftlint | multi-line array/closure argument followed by `], b:` / `}, b:` | taste |
|  |  | comments between arguments; trailing closures | not reported |
|  |  | tuple argument sharing a line inside parens | not reported |
|  |  | enum-case patterns are not calls | not reported |
|  |  | single-line / max-per-line options | covered |
| `multiline-comment-leading-asterisk-presence` | checkstyle | single-line block comment | not reported |
| `multiple-closures-with-trailing-closure` | swiftlint | all closures in parentheses | covered |
|  |  | one trailing closure; several labelled trailing closures | not reported |
| `multiple-string-literals` | checkstyle | empty string | covered |
|  |  | literal inside an annotation/attribute | **real false positive** |
| `multiple-variable-declarations` | pmd, checkstyle, biome | one declarator per line (pmd default) | taste |
|  |  | loop initializer (biome, pmd) | not reported |
|  |  | (near) `if let a, let b`, tuple pattern | not reported |
| `n-path-complexity` | pmd, checkstyle | none found |  |
| `nested-for-depth` | checkstyle | none found |  |
| `nested-if-depth` | checkstyle | none found |  |
| `nested-try-depth` | checkstyle | none found |  |
|  |  | near: do without catch (no try block) counted | **real false positive** |
| `nesting` | swiftlint | one type / two func levels, closures, accessors, switch, extension, protocol | not reported |
|  |  | ignore_coding_keys option (off by default) | taste |
| `newline-at-end-of-file` | checkstyle, detekt | empty file exempt | not reported |
|  |  | CRLF endings | not reported |
|  |  | CR-only endings (accepted by default) | outside: parser |
|  |  | `lineSeparator` option | taste |
| `nimble-operator` | swiftlint | `toEventually`, `haveCount` | not reported |
|  |  | matcher with `description:` | not reported |
| `no-empty-block` | swiftlint | `{ _ in }` closures, also with only a comment | covered / not reported |
|  |  | other comment-only bodies (owner decision: reported) | taste |
|  |  | disabled_block_types, allow_compact_empty_blocks | taste (no Ward option) |
| `no-extension-access-modifier` | swiftlint | plain / `nonisolated` extension | covered |
| `no-fallthrough-only` | swiftlint | fallthrough after another statement | covered |
|  |  | fallthrough into @unknown default | **real false positive** |
| `no-grouping-extension` | swiftlint | foreign type, protocol, `where` extension | covered |
| `no-magic-numbers` | swiftlint, typescript-eslint, biome | initializers, defaults, enum raw, ranges, tuples, shifts `<< >>`, colors, tests, previews, @available | covered |
|  |  | bitwise & \| ^ &= \|= operands (biome) | taste |
|  |  | radix: argument (biome parseInt) | taste |
|  |  | 2/10/24/60 anywhere (biome) | taste |
|  |  | array index, dictionary default, labelled/dictionary values (biome) | taste |
|  |  | ignoreEnums etc. (typescript-eslint, off by default) | not reported |
| `non-empty-atclause-description` | checkstyle, errorprone (unreachable) | selectable tags (option) | not reported |
|  |  | (near) description on the line after the tag | **real false positive** |
| `non-optional-string-data-conversion` | swiftlint | Data(x.utf8), .ascii, variable .utf8 | covered |
|  |  | .unicode / other encodings | not reported |
|  |  | include_variables option | taste (no Ward option) |
| `non-overridable-class-declaration` | swiftlint | `class`/`static` in a class | covered |
|  |  | `final class` member (counterpart's preferred form; Ward asks `static`) | taste |
| `notification-center-detachment` | swiftlint | removal in deinit | covered |
|  |  | removing another object | not reported |
|  |  | near: removeObserver(self) on something that is no notification center | **real false positive** |
|  |  | near: removing one named notification of self | taste |
| `ns-number-init-as-function-reference` | swiftlint | `.init(value:)` as reference or call | **real false positive** |
|  |  | `NSNumber(value:)` in a closure | covered |
| `nslocalizedstring-key` | swiftlint | concatenated string literals as key | **real false positive** |
|  |  | concatenated comment | not reported |
| `nslocalizedstring-require-bundle` | swiftlint | call with `bundle:` | covered |
| `nsobject-prefer-isequal` | swiftlint | plain Equatable class, struct | covered |
|  |  | enum; NSObject `==` over two different types; `isEqual` override | not reported |
| `number-separator` | swiftlint | short, grouped, fraction, hex/bin/octal, exponent | covered / not reported |
|  |  | minimum_length / exclude_ranges | taste |
| `numerical-prefixes-infixes-suffixes-character-case` | checkstyle | hex digits `E`/`F` are not infix/suffix | covered |
|  |  | `L` suffix (no Swift equivalent) | not reported |
| `one-declaration-per-file` | swiftlint | nested types, extensions | covered |
|  |  | actor plus its extensions | not reported |
| `one-statement-per-line` | checkstyle | `;` in string or comment | not reported |
|  |  | unnecessary `;` ignored: at end of line | not reported |
|  |  | unnecessary `;` ignored: before `}` | **real false positive** |
| `operator-usage-whitespace` | swiftlint | unary, ranges, generics, wrapped lines, comments, aligned `=` | covered / not reported |
|  |  | aligned `+` before trailing comments | taste |
| `optional-data-string-conversion` | swiftlint | String(bytes:), other decoder | covered |
|  |  | other String inits, .init forms | not reported |
|  |  | include/allow_implicit_init options | taste |
| `optional-enum-case-matching` | swiftlint | `case .x:` | covered |
|  |  | `_?` and `nil` in tuple patterns | not reported |
| `orphaned-doc-comment` | swiftlint | banner `////`, URL in doc comment | covered |
| `overload-methods-declaration-order` | checkstyle | comments between overloads | not reported |
|  |  | nested types grouped on their own | covered |
|  |  | order by parameter count (off by default) | not reported |
| `overridden-super-call` | swiftlint | super called, not an override | covered |
|  |  | `loadView` without super | not reported |
|  |  | super inside `defer` | not reported |
|  |  | `included`/`excluded` options | taste |
| `override-in-extension` | swiftlint | override in class body | covered |
|  |  | extension of an NSObject class in the same file | taste |
|  |  | `@objc @implementation extension` | **real false positive** |
|  |  | near: class nested inside an extension | **real false positive** |
| `parameter-name` | detekt, pmd, checkstyle, errorprone (unreachable), ruff | overridden methods skipped (checkstyle option off; ruff N803) | taste |
|  |  | lambda/catch parameters and closure-type labels apart | not reported |
|  |  | (near) `_x` | taste |
| `parameter-number` | detekt, checkstyle, eslint, swiftlint, ruff, typescript-eslint, biome (pylint unreachable) | overridden method / initializer (swiftlint, ruff skip; signature fixed) | **real false positive** |
|  |  | defaulted parameters not counted (swiftlint) | taste |
|  |  | initializers ignored (swiftlint) | taste |
|  |  | constructor limit 6 (detekt) - threshold, skipped | taste |
|  |  | annotated-by / data-class options | taste |
| `path-injection` | dotnet-analyzers | last path component only | covered |
|  |  | input validated (allow list, character check, prefix check) | **real false positive** |
| `pattern-matching-keywords` | swiftlint | let mixed with var | **real false positive** |
|  |  | bindings mixed with expressions, separate patterns, nesting | not reported |
|  |  | already combined keyword | covered |
| `period-spacing` | swiftlint | code, indented continuation lines, block comment | not reported |
| `prefer-asset-symbols` | swiftlint | `resource:` / `systemName:` / unlabelled `Image` | not reported |
|  |  | `named:` with a variable or interpolation | **real false positive** |
| `prefer-condition-list` | swiftlint | comma list; `\|\|`; `&&` in an assignment | covered |
|  |  | mixed `&&`/`\|\|`; `repeat … while`; `(f {})` | not reported |
| `prefer-key-path` | swiftlint | `{ $0 }`, chains, calls, operators, f {} | covered / not reported |
|  |  | immediately applied `{ $0.a }(b)` | **real false positive** |
|  |  | closure of `#Predicate` | **real false positive** |
|  |  | non-standard function `f { $0.a }`, extra arguments (restrict_to_standard_functions) | taste |
| `prefer-self-in-static-references` | swiftlint | `Self.`; other type names | covered |
|  |  | type named in its own extension; class named `Self` | not reported |
| `prefer-self-type-over-type-of-self` | swiftlint | type(of: other).m() | covered / not reported |
|  |  | `print(type(of: self))` (not a member access) | taste |
| `prefer-type-checking` | swiftlint | `as T != nil` (not `as?`) | not reported |
|  |  | `as? T? != nil` | taste |
| `prefer-zero-over-explicit-init` | swiftlint | a non-zero argument | not reported |
|  |  | `UIEdgeInsets` zeros (not listed) | not reported |
| `prefixed-toplevel-constant` | swiftlint | `k` name; locals in func/type; `var` | covered |
|  |  | access modifiers, computed, closure, local in `if`/`forEach` | not reported |
|  |  | near variant: `let` in a top-level `switch` case | **real false positive** |
|  |  | `only_private` option | taste |
| `private-action` | swiftlint | private/fileprivate method | covered |
|  |  | method inside private or fileprivate extension | **real false positive** |
| `private-outlet` | swiftlint | private/fileprivate, non-outlet | covered |
|  |  | weak private order | not reported |
|  |  | private(set) under allow_private_set (off by default) | taste |
| `private-over-fileprivate` | swiftlint | members, nested types | covered |
|  |  | fileprivate extension (validate_extensions off) | not reported |
| `private-subject` | swiftlint | local `let`, `private`/`fileprivate`, protocol requirement | not reported |
|  |  | local `var` inside a function | **real false positive** |
| `private-swiftui-state` | swiftlint | private / fileprivate | covered |
|  |  | local `@State` inside a getter | **real false positive** |
|  |  | `@Previewable @State` in `#Preview` | not reported |
|  |  | non-View type (`struct Plain`, observable class) | taste |
| `private-unit-test` | swiftlint | @objc private test in @objc private class | **real false positive** |
|  |  | test-named private method outside a test class | **real false positive** |
|  |  | private method with parameters or result | covered |
| `prohibited-interface-builder` | swiftlint | plain property; `@objc` / `@IBAction` method | not reported |
| `prohibited-super-call` | swiftlint | override without super | covered |
|  |  | non-override updateLayer / providePlaceholder without super | not reported |
|  |  | excluded/included options | taste |
|  |  | loadView(animated:) calling super (near variant) | **real false positive** |
| `protocol-property-accessors-order` | swiftlint | `{ get set }` | covered |
|  |  | `{ get }` | not reported |
| `quick-discouraged-call` | swiftlint | `@TestState`, `beforeEach`, `it`, `itBehavesLike` | covered |
|  |  | other hooks, `xit`/`fit`, `x/f` groups and behaves-like, `#if` | not reported |
|  |  | `describe` in a class that is not a QuickSpec (file imports Quick) | taste |
|  |  | near variant: `forEach` generating examples in `describe` | **real false positive** |
| `quick-discouraged-focused-test` | swiftlint | unfocused calls | covered |
|  |  | (near) a project function named `fit` with a trailing closure | **real false positive** |
| `quick-discouraged-pending-test` | swiftlint | `it` / `describe` / `itBehavesLike` | not reported |
| `raw-value-for-camel-cased-codable-enum` | swiftlint | explicit raw values, non-Codable | covered |
|  |  | associated values, all-caps names | not reported |
|  |  | Int/Double raw-value enum with an implicit camel case | **real false positive** |
| `reduce-boolean` | swiftlint | numeric or labelled initial value, reduce(into:) | covered |
|  |  | near: parity fold, no allSatisfy/contains form | **real false positive** |
| `reduce-into` | swiftlint | `reduce(into:)` | covered |
|  |  | class accumulator `reduce(MyClass())` | not reported |
| `redundant-discardable-let` | swiftlint | `_ =`, if/guard/while/async let _, typed `let _: T` | not reported |
|  |  | SwiftUI `var body`, closures, #Preview, previews | covered / not reported |
|  |  | `let _ =` in a `@ViewBuilder` func | **real false positive** |
| `redundant-final` | swiftlint | final class; `final` members of open class | covered |
|  |  | actor, global actor, classes nested in actor | not reported |
| `redundant-modifier` | detekt (section missing), pmd, checkstyle | `internal(set)`, `internal import` | covered |
|  |  | (near) `internal` that changes access inside a `public`/`package`/`private` extension (cf. checkstyle: modifier whose removal breaks code) | **real false positive** |
| `redundant-nil-coalescing` | swiftlint | non-nil right side | covered |
| `redundant-objc-attribute` | swiftlint | `@objc @NSCopying`, private `@objc` | not reported |
|  |  | (near) `@objc(customName) @IBAction/@IBInspectable` | **real false positive** |
| `redundant-protocol` | periphery (unreachable) | periphery page unreachable | not reviewed |
| `redundant-public-accessibility` | periphery | not reviewed (documentation unreachable) | not reviewed |
| `redundant-self` | swiftlint | init, shadowing, closures, weak self, switch bindings | covered / not reported |
|  |  | self outside closures in a method (only_in_closures) | taste |
|  |  | `self.x` after `guard let self` in an Optional extension | **real false positive** |
| `redundant-sendable` | swiftlint | no global actor / no Sendable | covered |
|  |  | actor; global-actor protocol; unlisted custom actor | not reported |
|  |  | `global_actors` option | taste |
| `redundant-set-access-control` | swiftlint | `private(set) var` in a private class, `public internal(set)` | not reported |
| `redundant-string-enum-value` | swiftlint | no values, Int values, different strings | covered |
|  |  | enum where only some cases repeat the name | taste |
| `redundant-type-annotation` | swiftlint | protocol type, generics mismatch, literals, member access | covered / not reported |
|  |  | @IBInspectable property | **real false positive** |
|  |  | ignore_properties option | taste |
| `redundant-void-return` | swiftlint | other return types, optional Void | covered |
|  |  | IUO Void; subscript | not reported |
|  |  | `include_closures` option | taste |
| `regex-injection` | dotnet-analyzers (CA3012) | escaped pattern | covered |
|  |  | only non-special characters allowed (filter / allSatisfy) | **real false positive** |
|  |  | value picked from a fixed table | **real false positive** |
|  |  | match timeout (no Swift counterpart) | not reported |
| `regexp-singleline` | checkstyle | none found (format is configuration) |  |
|  |  | near: trailing blanks inside a multiline string literal | **real false positive** |
| `return-count` | detekt, pmd, checkstyle, ruff, pylint (unreachable) | `equals` excluded (checkstyle), `compareTo`/`equals` (pmd): `==`, `equals` | taste |
|  |  | guard clauses allowed (pmd option off) | taste |
|  |  | returns of closures counted apart | covered |
| `return-value-from-void-function` | swiftlint | bare return, typed func, closure, init nil, `return;` | covered / not reported |
|  |  | return in a local computed property inside a Void func | **real false positive** |
| `self-binding` | swiftlint | `let self = self` | covered |
|  |  | other names bound from themselves | not reported |
|  |  | `bind_identifier` option | taste |
| `self-in-property-initialization` | swiftlint | lazy property, local object in closure | covered |
|  |  | closure initializer without self | not reported |
| `shorthand-argument` | swiftlint | short closures, `$0` in string | covered |
|  |  | multi-line operator chain, `$0.a + $0.b` | not reported |
| `shorthand-operator` | swiftlint | `+=` already used | covered |
|  |  | different target / operand order; ternary | not reported |
|  |  | body of the matching operator func (`lhs = lhs - rhs` in `-=`): rewrite recurses | **real false positive** |
|  |  | `x = x * 60 + v` (rewrite changes the value) | **real false positive** |
| `shorthand-optional-binding` | swiftlint | other value, call, cast, `self.x`, backticked `self` | not reported |
| `simplify-boolean-return` | pmd, checkstyle, ruff (pylint unreachable) | non-boolean returns | covered |
|  |  | near: `if #available` / `#unavailable` | **real false positive** |
|  |  | near: `if let _ = x` | not reported |
|  |  | near: `if p, q` | right finding |
| `single-test-class` | swiftlint | non-test classes | covered |
|  |  | `test_parent_classes` option | taste |
| `sorted-enum-cases` | swiftlint | case-insensitive, same line, @frozen, raw order | covered |
|  |  | associated values, exBoyfriend | not reported |
| `sorted-first-last` | swiftlint | `min()/max()`, plain `sorted()` | covered |
|  |  | `sorted(byKeyPath:)`, `firstIndex`/`lastIndex` | not reported |
|  |  | `sorted().first(where:)` / `.last { }` | **real false positive** |
| `sql-injection` | dotnet-analyzers | bound parameters / constant text | covered |
|  |  | validated input (allow list, digits only) | **real false positive** |
|  |  | near: text holds no user input (ternary on input picks a constant) | **real false positive** |
| `sql-string-formatting` | ruff | (near) `execute` text that is no SQL (ruff: only SQL-like strings) | not fixed: low certainty |
|  |  | (near) interpolated constant / PRAGMA literal | taste (low certainty) |
| `static-operator` | swiftlint | static operators in types/extensions | covered |
|  |  | near: operator on tuples or function types, or unconstrained generics | **real false positive** |
| `static-over-final-class` | swiftlint | `static`; `class func` in an open class | covered |
|  |  | subscript; nested class in a final class | not reported |
| `static-variable-name` | checkstyle | constants (`static let`) not checked | not reported |
|  |  | leading `_` | covered |
|  |  | applyTo* visibility switches (all on) | taste |
|  |  | near: `override class var` of a framework name | **real false positive** |
|  |  | near: the words in a comment or string | **real false positive** |
| `strong-iboutlet` | swiftlint | weak property without `@IBOutlet` | not reported |
| `summary-javadoc` | checkstyle | documentation with only a return tag needs no period | not reported |
|  |  | summary ends at the first block tag | covered |
|  |  | inheritDoc-only summary (no Swift form) | not reported |
| `superfluous-else` | swiftlint | first branch does not exit, else-if | covered / not reported |
|  |  | `if #available` … else | taste |
|  |  | `if #unavailable { return } else { new API }` | **real false positive** |
|  |  | if used as an expression / implicit return (near) | **real false positive** |
| `switch-case-on-newline` | swiftlint | case body on next line; `if case`; labels | covered |
|  |  | comments after label; `where` on next line; `#selector` | not reported |
| `syntactic-sugar` | swiftlint | `Array<X>.Index`, `Optional<X>.self/.Type/.none`, `Foo.Optional` | not reported |
|  |  | `case Optional<Any>.none` | covered |
|  |  | generic nested inside `IndexingIterator<…>.self` | taste |
| `test-case-accessibility` | swiftlint | private, override, test funcs, nested, non-test class | covered |
|  |  | static allTests | **real false positive** |
|  |  | override static/class, private struct, locals in init | not reported |
|  |  | allowed_prefixes option | taste |
| `tls-verification-disabled` | ruff, ruff, dotnet-analyzers | custom validation of one certificate (CA5359): pinned-certificate compare | **real false positive** |
|  |  | validation in a helper function | **real false positive** |
|  |  | trust evaluated first | covered |
| `todo-comment` | detekt, checkstyle, eslint, swiftlint, ruff (pylint unreachable) | word merely ending in TODO (`notaTODO:`) | **real false positive** |
|  |  | TODO without colon / in a string | not reported |
|  |  | lower case, FIXME (not the default of checkstyle) | taste |
|  |  | TODO with issue link (TD003 only) | taste |
| `toggle-bool` | swiftlint | toggle already used | covered |
|  |  | negation of another value or of a call | not reported |
| `trailing-closure` | swiftlint | several closures, if/while condition, non-last, IIFE | covered / not reported |
|  |  | call in `for … in` sequence, `where`, `guard`, `else if` | **real false positive** |
|  |  | only_single_muted_parameter | taste |
| `trailing-comment` | checkstyle, eslint | own-line comments; string contents | covered |
|  |  | comment after `}` / `)` / `;` (checkstyle default `format`) | taste |
|  |  | comment in the middle of a line (checkstyle accepts, eslint does not) | taste |
| `trailing-semicolon` | swiftlint | `;` between two statements on a line | not reported |
| `type-body-length` | swiftlint | extensions and protocols excluded by default | taste |
|  |  | comment and blank lines not counted | taste |
| `type-contents-order` | swiftlint | full default order, lifecycle/IB members, @available var | covered / not reported |
| `type-name` | detekt, pmd, checkstyle, ktlint (unreachable), swiftlint, ruff | private types may start with `_` (swiftlint) | taste |
|  |  | backticked names | not reported |
|  |  | typealias / associatedtype | not reported |
|  |  | `_Previews` suffix | covered |
| `typesafe-array-init` | swiftlint | `Result.map`, custom `map` type | covered |
| `unavailable-condition` | swiftlint | `#unavailable`, `else` with work | covered |
|  |  | empty (commented) body followed by `else if #available` | taste |
| `unnecessary-null-check-with-instance-of` | checkstyle | none found |  |
| `unnecessary-parentheses` | detekt, pmd, checkstyle, errorprone (unreachable) | clarifying `(a && b) \|\| c` | covered |
|  |  | balancing, `p == (q <= r)`, `!(a >= b)`, bitwise | not reported |
|  |  | near variant: parentheses required around a trailing closure in a condition | **real false positive** |
|  |  | `allowForUnclearPrecedence` / `ignoreClarifying` options | taste |
| `unneeded-break-in-switch` | swiftlint | lone `break` arm; `break` in loop/`if`/`do` inside a case | not reported |
|  |  | (near) `break` ending a switch case inside a loop | right finding |
| `unneeded-escaping` | swiftlint | forward, async, return, stored | covered |
|  |  | nested closure, tuple, locals, chains, ternary, global, mutating | not reported |
|  |  | @autoclosure parameter called inside a call argument | **real false positive** |
| `unneeded-override` | swiftlint | changed/more args, @objc, extra statement, default value | covered |
|  |  | @available(unavailable), twice, try!/try?, closures passed | not reported |
|  |  | affect_initializers / excluded_methods | taste |
| `unneeded-synthesized-initializer` | swiftlint | labels, default, private var/init, failable | covered |
|  |  | throws, static, side effects, order, several inits, `@inlinable`, `unavailable` | not reported |
|  |  | wrapper/builder attribute on a parameter (`init(@Clamped b:)`) | **real false positive** |
| `unneeded-throws-rethrows` | swiftlint | `throw`/`try`, protocol requirement, closure types | covered |
|  |  | `for try await`, throwing getter | not reported |
|  |  | near: base-class hook whose override throws | **real false positive** |
| `unowned-variable-capture` | swiftlint | weak captures | covered |
|  |  | `unowned` stored property; plain closure parameter | not reported |
|  |  | `unowned(unsafe)` (option, default off; Ward never reports it) | not reported |
| `unsafe-reflection` | dotnet-analyzers (CA3011) | literal name | covered |
|  |  | excluded symbols (config) | taste |
|  |  | name checked against a list first (low certainty, hidden by default) | taste |
| `untrusted-deserialization` | dotnet-analyzers | type restriction set on the reader (requiresSecureCoding = true) | **real false positive** |
|  |  | secure unarchivedObject(ofClass:) API | covered |
|  |  | input known to be trusted | taste |
|  |  | near: own type with a method named unarchiveObject | **real false positive** |
| `untrusted-redirect` | dotnet-analyzers | value validated against an allow list (CA3007): `contains` in `if`/`guard` | **real false positive** |
|  |  | (near) lookup in a constant table; `case "/x":` branch | **real false positive** |
|  |  | constant URL when input only tested | not reported |
|  |  | numeric conversion | covered |
| `untyped-error-in-catch` | swiftlint | typed cast, pattern, where clause, bare catch | not reported |
| `unused-closure-parameter` | swiftlint | `$name` read as `name` or `$name` | **real false positive** |
|  |  | name read through backticks / `_ = `-style uses (`` `foo` in _ = foo ``, `foo in _ = `foo` ``) | **real false positive** |
|  |  | `` `class` in `class`.x ``, typed params, `self`, interpolation, nested closure | not reported |
| `unused-control-flow-label` | swiftlint | label used by break/continue (any statement kind, own line) | not reported |
| `unused-declaration` | swiftlint, periphery(unreachable) | public, @objc, protocol witness, enum used in strings | covered |
|  |  | codable keys, XCTest, if let, previews, @IBAction, override, @main | not reported |
|  |  | @resultBuilder build… methods | **real false positive** |
|  |  | `dynamicallyCall` of @dynamicCallable (near) | **real false positive** |
| `unused-enumerated` | swiftlint | both used, no destructuring, nested tuple, map forms | not reported |
|  |  | chain after enumerated() that reads offset or element | **real false positive** |
|  |  | other chain after enumerated() that could drop it | right finding |
| `unused-local-variable` | pmd, typescript-eslint, checkstyle, eslint, biome, ruff (errorprone, pylint, vulture unreachable) | `_` / `_name` | not reported |
|  |  | names starting `ignored`/`unused` (pmd) | taste |
|  |  | one part of a tuple unused (ruff skips it) | not reported |
|  |  | near: read only inside `\#(…)` of a raw string | **real false positive** |
|  |  | value held only for its lifetime (using declarations; off by default) | taste |
| `unused-optional-binding` | swiftlint | real binding | covered |
|  |  | partly used tuple; `case .some(_)`; `_ =` | not reported |
|  |  | `ignore_optional_try` (default off: reported) | right finding |
| `valid-ibinspectable` | swiftlint | typed supported var, optional reference, private | covered |
|  |  | computed var in extension; optional with `didSet`; IUO reference | not reported |
|  |  | near variant: `Swift.Int`, `CoreGraphics.CGFloat`, `Optional<String>` | **real false positive** |
| `variable-declaration-usage-distance` | pmd, checkstyle | `let` (final) exempt | not reported |
|  |  | time measurement exempt (pmd) | **real false positive** |
|  |  | other declarations do not count (pmd, checkstyle): group used in one statement | **real false positive** |
|  |  | first use in an inner closure | covered |
|  |  | first use in a nested block after 4 statements | right finding |
| `variable-shadowing` | swiftlint | parameters, if let x = x, sibling loops, member vs local | covered / not reported |
|  |  | shorthand if/guard/while let, self.x / Self.x bindings | not reported |
|  |  | ignore_parameters option | taste |
| `vertical-parameter-alignment` | swiftlint | first param on new line, multiline defaults/tuples, attributes, non-ASCII | not reported |
| `vertical-parameter-alignment-on-call` | swiftlint | aligned; one per line | covered |
|  |  | several per line; single closure; `}, completion:` on the closing line; multi-line array | not reported |
|  |  | `completion:` on its own line after a multi-line closure argument | taste |
| `void-function-in-ternary` | swiftlint | return, argument, one-line func, map closure, assignments = += -= *= | covered / not reported |
|  |  | implicit return of multi-line computed property / subscript (and one-line in a type) | **real false positive** |
|  |  | `&<<=` and other compound assignments | **real false positive** |
|  |  | if-expression branch value | **real false positive** |
| `void-return` | swiftlint | `-> Void` | covered |
|  |  | function types returning closures `-> () throws -> Void` etc. | not reported |
| `weak-cipher` | ruff, dotnet-analyzers (CA5351, CA5358) | name only in a comment or string (not used for crypto) | **real false positive** |
|  |  | constant only compared to refuse it | **real false positive** |
|  |  | expert-approved use | taste |
| `weak-delegate` | swiftlint | computed property, `...Notified`, name without suffix, protocol requirement | not reported |
|  |  | `@UIApplicationDelegateAdaptor` / `@NSApplicationDelegateAdaptor` | **real false positive** |
|  |  | local variable in a function | **real false positive** |
|  |  | (near) closure-typed `...Delegate` property | **real false positive** |
| `weak-hash` | ruff, dotnet-analyzers | use declared not security related | taste |
|  |  | near: name only in a comment or string | **real false positive** |
| `weak-key-size` | ruff, dotnet-analyzers | EC keys of 224+ bits | covered |
| `weak-tls-protocol` | ruff (S502-S504), dotnet-analyzers (CA5364, CA5397) | comment or string | covered |
|  |  | `case .TLSv10:` pattern | not reported |
|  |  | version only compared to refuse it (not used to enable) | **real false positive** |
|  |  | legacy server that cannot be upgraded | taste |
| `xct-specific-matcher` | swiftlint | booleans against optionals, plain asserts | covered |
|  |  | literal arrays, tuples, type/identity comparisons | not reported |
|  |  | matchers option | taste |
| `xctfail-message` | swiftlint | message from a variable | not reported |
| `xml-external-entities` | dotnet-analyzers | external access left off / never option | covered |
|  |  | near: option removed, subtracted or only tested | **real false positive** |
| `xml-injection` | dotnet-analyzers | XML-encoding the input (CA3009): platform `CFXMLCreateStringByEscapingEntities` | **real false positive** |
|  |  | XML-encoding with a hand-written replace chain | taste |
|  |  | text-content API / numeric conversion | covered |
| `xpath-injection` | dotnet-analyzers (CA3008) | number conversion | covered |
|  |  | value picked from a fixed table | **real false positive** |
|  |  | checked against a list / digits only | **real false positive** |
|  |  | quotes removed or escaped | **real false positive** |
| `yoda-condition` | swiftlint, errorprone (unreachable) | constant on the right | covered |
|  |  | `a + 1 == 2`, `?? 0 == 2`, `& 1 == 1`, `== nil`, string on right | not reported |
|  |  | near variant: two literals `1 == 1` (no variable to move) | **real false positive** |

### Opt-in

| rule | counterparts | exception probed | verdict |
|---|---|---|---|
| `accessibility-label-for-image` | swiftlint | Image(decorative:) | covered |
|  |  | Image(_, label:) | not reported |
|  |  | .accessibilityHidden(true) | covered |
|  |  | .accessibilityLabel | covered |
|  |  | old .accessibility(hidden:) / .accessibility(label:) | **real false positive** |
|  |  | SwiftUI.Image qualified | not reported |
|  |  | container hidden / children ignore or combine | not reported |
|  |  | Button/NavigationLink labelled or with Text | not reported |
|  |  | Label icon (both forms) | covered / not reported |
|  |  | image built in a property, labelled at use (documented known FP) | known limit |
| `annotation-on-same-line` | checkstyle | parameter annotations (not in default tokens) | not reported |
|  |  | attribute arguments wrapped over lines, attribute then target | not reported |
| `array-init` | swiftlint | map that transforms the element | covered |
|  |  | map on Result or Optional (documented false positive) | **real false positive** |
| `array-trailing-comma` | checkstyle | inline array; `]` on the last element line | covered |
|  |  | `[` on the last element line, `]` below (`[0\n]`) | taste |
|  |  | `alwaysDemandTrailingComma` option | taste |
| `async-without-await` | swiftlint | actor init, nested async, for await, while let await | not reported |
|  |  | async let with no await | **real false positive** |
|  |  | function types, closures, protocol requirements | covered |
|  |  | @concurrent function | covered |
|  |  | override of an async member | not reported |
| `attributes` | swiftlint | variable attributes on the same line, IBAction/NSManaged alone | not reported |
|  |  | @objc above an `@IBAction func` / `@NSManaged func` line | **real false positive** |
|  |  | attribute with arguments on the line above a variable | taste |
|  |  | func/type attributes above, escaping/autoclosure, imports | not reported |
| `avoid-nested-blocks` | eslint | labelled block used as a jump target | **real false positive** |
|  |  | block that declares its own locals (also defer, object lifetime) | taste |
|  |  | sole block of a switch case (option off by default) | right finding |
|  |  | do with catch | covered |
| `contrasted-opening-brace` | swiftlint | closures, trailing closures, `#/…{/#`, brace after comment, else-if | not reported |
| `duplicate-code` | cpd | identifiers, literals and annotations ignored when comparing (off by default) | covered: Ward has the three options, off |
|  |  | comment markers that switch the check off around a block | taste |
| `empty-count` | swiftlint | comparison with other numbers; `isEmpty` | covered |
|  |  | non-zero hex/binary/octal; `discount`; bare `count` parameter/local/closure | not reported |
|  |  | `count == 0` inside a TipKit `#Rule` macro | **real false positive** |
| `explicit-acl` | swiftlint | private members, extensions, locals, protocol requirements, `private extension` | covered |
| `explicit-top-level-acl` | swiftlint | nested types, extensions | not reported |
| `explicit-type-interface` | swiftlint | static/class var, multiple typed | covered / not reported |
|  |  | excluded / allow_redundancy options | taste |
| `expression-over-block-lambda` | checkstyle, eslint, biome | multi-statement; bare `return`; `{}` | covered |
|  |  | single expression call `{ bar() }` | not reported |
|  |  | multi-line body holding one `return` (checkstyle allows; eslint/biome do not) | taste |
|  |  | body with a comment (biome ignores) | taste |
| `extension-access-modifier` | swiftlint | mixed levels, extension already has level | covered |
|  |  | conformance extension with public members | **real false positive** |
|  |  | all members private (moving it makes them fileprivate) | **real false positive** |
|  |  | all members open (`open extension` not allowed) | **real false positive** |
|  |  | single `internal private(set)` member | taste |
| `generic-type-name` | swiftlint | plain generics, type arguments, typealias | covered / not reported |
|  |  | backticked name via excluded | taste |
|  |  | value generic `<let count: Int>` | outside: parser |
| `identifier-name` | swiftlint, errorprone (unreachable) | `id` excluded | not reported |
|  |  | leading `_` on private/fileprivate (swiftlint) | taste |
|  |  | static property starting with a capital | taste |
|  |  | leading acronym (`XMLString`) | taste |
|  |  | `URL` | not reported |
|  |  | `override` members keep the base name | **real false positive** |
|  |  | operator functions, backticked names | covered |
| `legacy-objc-type` | swiftlint | NSDataDetector, NSStringFromClass, nested names | not reported |
|  |  | allowed_types option | taste |
| `magic-number` | detekt, checkstyle, eslint, ruff (pylint unreachable) | -1, 0, 1, 2 (and 1.0, hex) | covered |
|  |  | direct constant declaration | covered |
|  |  | constant defined by an expression (checkstyle) | **real false positive** |
|  |  | enum raw value (detekt/eslint report by default; Swift needs a literal) | **real false positive** |
|  |  | near: `#if swift(>=…)` / `compiler(>=…)` version | **real false positive** |
|  |  | `#available` / `@available` version | not reported |
|  |  | constant holding array or call arguments | taste |
|  |  | property / local var declaration (detekt) | taste |
|  |  | named argument (detekt) | taste |
|  |  | default parameter value | taste |
|  |  | hashValue / hash function (detekt) | taste |
| `member-name` | detekt | private backing name with leading underscore | taste |
|  |  | serialVersionUID exclusions (no Swift form) | not reported |
|  |  | near: override property cannot be renamed | **real false positive** |
| `method-name` | checkstyle, ruff | overriding method | **real false positive** |
|  |  | factory function named like the type it creates | taste |
|  |  | method named like its type is not allowed by default | right finding |
|  |  | operator functions | covered |
| `method-type-parameter-name` | checkstyle | none found |  |
| `naming` | eslint | leading underscore | covered |
|  |  | trailing underscore | taste |
|  |  | all-caps constant | taste |
|  |  | uses and property reads are not flagged, only definitions | not reported |
| `no-array-trailing-comma` | checkstyle | none found |  |
| `no-code-in-file` | checkstyle | none found |  |
| `object-literal` | swiftlint | literals, variables, interpolation | not reported |
|  |  | systemName/named color/bundle inits (near) | not reported |
| `prefer-nimble` | swiftlint | Nimble matchers | covered |
|  |  | near: non-XCTest name starting with XCTAssert | **real false positive** |
| `required-deinit` | swiftlint | struct | covered |
|  |  | enum, protocol, nested classes with deinit | not reported |
|  |  | near variant: `actor` reported as "the class" | taste |
| `simplify-boolean-expression` | pmd, checkstyle, biome (pylint unreachable) | a == b, `\|\|`/`&&` ternary condition, `x == nil ? false : y`, !x | covered / not reported |
|  |  | optional chain == true | covered |
| `strict-fileprivate` | swiftlint | private and other access levels | covered |
| `unavailable-function` | swiftlint | already unavailable init | covered |
|  |  | fatalError as a fall-back after other code, Never with work before | not reported |
|  |  | near: Never helper whose whole body is fatalError | **real false positive** |
|  |  | near: member of an unavailable class | **real false positive** |
| `unhandled-throwing-task` | swiftlint | do-catch, `try?`, stored in `let` | covered |
|  |  | `Task<Void, …>`, `try!`, `.value`/`.result`, property assignment, `return Task` | not reported |
|  |  | implicit return of a func / computed property | **real false positive** |
|  |  | `try` inside `Result { }` in the task | **real false positive** |
| `unused-parameter` | swiftlint | wildcard _ name | not reported |
|  |  | use inside a nested function | not reported |
|  |  | if let shorthand | covered |
|  |  | shadowing local initialized from the parameter | not reported |
|  |  | backticked name | not reported |
|  |  | nested scope declares the same name; outer one unused | right finding |
|  |  | underscore-prefixed name (option off by default; Ward exempts) | covered |
|  |  | names ignored / expected allowed | taste |
| `unused-setter-value` | swiftlint | newValue / set(name) used | covered |
|  |  | empty setter of an override | **real false positive** |

## Exceptions that are taste (the owner decides)

| rule | exception | Ward option today | recommendation |
|---|---|---|---|
| `abbreviation-as-word-in-name` | allowed-abbreviation list, constants, `class` members | `pattern` | leave; treat `class` like `static` |
| `accessibility-trait-for-button` | double tap | none | follow the counterpart: the button trait does not make a double tap reachable |
| `blanket-disable-command` | file-wide rules may stay disabled | none | adopt the default list; `next`/`this` rarely fits them |
| `capture-variable` | IUO var assigned once | none | keep |
| `closure-body-length` | comments, blanks, braces not counted | limit only | consider skipping comment/blank lines |
| `command-injection` | excluded symbols | none | leave |
| `conditional-returns-on-newline` | `if_only` | none | keep |
| `cookie-missing-secure` | app-wide cookie policy | none | leave |
| `custom-import-order` | case-insensitive order (swiftlint); Ward uses code-unit order, so `kite` before `Lemur` is reported | none | consider case-insensitive for Swift: standard preset, error severity, and it is the Swift counterpart's order |
| `custom-import-order` | blank-line groups | none | keep |
| `cyclomatic-complexity` | `fallthrough` not counted; switch as one point; ignore cases | `max` only | subtract `fallthrough`-only cases (`case a, b` already counts once); no new options |
| `discouraged-default-parameter` | access levels | none | keep |
| `duplicate-code` | comment markers that switch the check off around a block | `ward:ignore` comments | keep |
| `duplicate-conditions` | side-effecting calls repeated | none | keep |
| `empty-block` | comment-only block | none | keep reporting (matches the owner decision for no-empty-block) |
| `empty-block` | loop with work in its condition | none | keep |
| `empty-catch-block` | parameter named ignored/expected/_ | none (a comment works) | leave |
| `explicit-initialization` | `onlyObjectReferences` | none | keep |
| `file-length` | skip comment/blank lines | `max` only | keep default; no option needed |
| `file-name` | unqualified nested name | none | keep |
| `file-name-no-space` | excluded | none | keep |
| `force-unwrapping` | literal-argument functions | none (not seen in rule def) | keep reporting; an option only if asked |
| `function-default-parameter-at-end` | leading #isolation parameter | none | adopt |
| `function-name-whitespace` | `generic_spacing` | none | keep |
| `google-method-name` | `_` in test names, between digits | `pattern` | consider allowing in XCTest / `@Test` methods |
| `hidden-field` | allow list | none | leave |
| `illegal-import` | allow list | none | leave |
| `implicit-optional-initialization` | `style` | none | keep |
| `implicitly-unwrapped-optional` | `@IBOutlet` | none | adopt: it is the counterpart default and the Xcode idiom |
| `insecure-cookie` | non-sensitive cookie | none | keep |
| `invisible-character` | strings only | none | leave (comments matter for hidden text) |
| `javadoc-method` | `override` needs no tags | none | exempt `override` (the base documents them) |
| `javadoc-method` | `Throws` not validated by default | none | keep |
| `large-tuple` | `Regex` output tuples | none | keep (same default) |
| `line-ending` | CRLF/CR | none | option only if asked |
| `line-length` | `@testable`/`public import`, raw strings, single word, color literals | `ignore-pattern`, `max` | widen default to `^(@testable | public )?import` |
| `local-variable-name` | wrapper `_count`, local type statics | `pattern` | keep |
| `modifier-order` | `override` first | none | keep the Checkstyle order; note that it conflicts with swiftlint's default |
| `multiline-call-arguments` | `], b:` / `}, b:` | none | adopt: compare start lines (`S/files.rs` `multiline_call_arguments`); common idiom |
| `multiple-variable-declarations` | one per line in one `let` | none | keep (checkstyle reports it) |
| `nesting` | ignore_coding_keys | none | keep |
| `newline-at-end-of-file` | `lineSeparator` | none | keep |
| `no-empty-block` | comment-only bodies; block-type and compact options | none | keep (owner decision) |
| `no-magic-numbers` | bitwise operands, radix:, shift-assign variants | ignore-numbers only | adopt bitwise and radix: |
| `no-magic-numbers` | 2/10/24/60, indices, dictionary/labelled values | ignore-numbers | keep |
| `non-optional-string-data-conversion` | include_variables | none (off = counterpart default) | keep |
| `non-overridable-class-declaration` | `final class` accepted | none | decide: Ward asks the opposite of the counterpart default; keep only if `static` is intended |
| `notification-center-detachment` | removeObserver(self, name:) in e.g. a disappear method | none | consider exempting: moving it to deinit changes behaviour (judgement call) |
| `number-separator` | minimum length, ranges | none | keep |
| `operator-usage-whitespace` | aligned operators before comments | none | keep |
| `optional-data-string-conversion` | implicit-init options | none | keep |
| `overridden-super-call` | `included`/`excluded` | none | no change |
| `override-in-extension` | NSObject subclass extension | none | leave |
| `parameter-name` | overrides, `_x` | `pattern` | keep |
| `prefer-key-path` | only standard functions | none | adopt (unknown callees may not accept a key path) |
| `prefer-self-type-over-type-of-self` | `type(of: self)` not used for a member | none | keep; in a protocol extension `Self` may differ from the dynamic type (unverified) |
| `prefer-type-checking` | `as? T? != nil` | none | keep |
| `prefixed-toplevel-constant` | `only_private` | none | keep |
| `private-outlet` | allow private(set) | none | keep |
| `private-swiftui-state` | non-View types | none | leave |
| `prohibited-super-call` | excluded/included; NSView, NSFileProvider methods | none | keep |
| `quick-discouraged-call` | non-QuickSpec class | gated on `import Quick` | keep |
| `redundant-self` | only in closures | none | keep |
| `redundant-sendable` | `global_actors` | none | keep |
| `redundant-string-enum-value` | enum mixing explicit and repeated values | none | keep |
| `redundant-type-annotation` | ignore_properties | none | keep |
| `redundant-void-return` | `include_closures` | none | keep |
| `return-count` | `==`/`equals`, guard clauses | `max` only | keep; maybe exempt `==` |
| `self-binding` | `bind_identifier` | none | keep |
| `single-test-class` | parent classes | none | keep (probe also showed a QuickSpec class is not counted: a miss) |
| `sql-string-formatting` | constant interpolation | none (low certainty) | optionally skip interpolations of in-file `static let` literals |
| `superfluous-else` | `if #available` else | none | keep |
| `syntactic-sugar` | generic argument before `.self` | none | leave |
| `test-case-accessibility` | allowed prefixes | none | keep |
| `todo-comment` | FIXME, lower case, issue link | none | leave |
| `trailing-closure` | only single unlabelled | none | keep |
| `trailing-comment` | after `}` `)` `;`; mid-line | none | allow closers only if reports appear; keep mid-line |
| `type-body-length` | extensions/protocols excluded; comments not counted (swiftlint) | max only | consider not counting comment/blank lines; passing fixture only stays under 300 because of its size |
| `type-name` | private `_Type` | `pattern` | keep |
| `unavailable-condition` | `else if #available` chain | none | leave |
| `unnecessary-parentheses` | clarifying options | none needed (already silent) | keep |
| `unneeded-override` | initializers, excluded methods | none | keep |
| `unsafe-reflection` | list-checked name (low certainty) | none | leave |
| `untrusted-deserialization` | trusted input | none | keep |
| `unused-local-variable` | `ignored`/`unused` prefixes, lifetime holders | `_name` | leave |
| `variable-shadowing` | ignore_parameters | none | keep |
| `vertical-parameter-alignment-on-call` | `completion:` after multi-line closure | none | adopt: aligned form is unusual |
| `weak-hash` | non-security use | none | keep |
| `xct-specific-matcher` | matcher set | none | keep |
| `xml-injection` | hand-written escaping chain | none | keep (not provable) |
| `accessibility-label-for-image` | image built in a property, labelled where it is used | none | keep: needs a use analysis, and the documentation names it as a limit |
| `array-trailing-comma` | `[0\n]`; always-demand | none | optionally allow `[`-line case |
| `attributes` | arguments-bearing attribute above a variable | none | adopt (counterpart default; usual for @available, @AppStorage; avoids long lines) |
| `avoid-nested-blocks` | block with own locals / defer | none | keep; "move into a function" still works |
| `constant-name, member-name` | private leading underscore (detekt) | pattern | keep |
| `explicit-type-interface` | excluded, allow_redundancy | none | keep |
| `expression-over-block-lambda` | multi-line one-return; commented body | none | keep; consider skipping commented bodies |
| `extension-access-modifier` | `internal private(set)` single member | none | keep |
| `function-length` | skip comments and blank lines | `max` only | leave |
| `generic-type-name` | excluded names | none | keep |
| `identifier-name` | private `_` prefix, static capital, leading acronym | `skip-generated`, fixed pattern | allow the private `_` prefix and acronym prefix (common Swift); static capital optional |
| `lambda-parameter-name, local-final-variable-name` | `xOffset`-shaped names (checkstyle/detekt defaults allow) | pattern | consider allowing: common Swift names, preset rules at error severity |
| `legacy-objc-type` | allowed_types | none | keep |
| `magic-number` | constant arrays/call args, `var`/default/named argument, hash | none | exempt literal arrays/calls in `let`; leave the rest |
| `magic-number` | a `let` computed from literals, such as `24 * 60 * 60` | none | owner decides: accepted so far for TypeScript and JavaScript only |
| `method-name` | factory named like type (detekt) | pattern | keep |
| `missing-docs` | accessor/name/line-count options | none | leave |
| `naming` | trailing underscore, all-caps constants (eslint) | none | keep (Swift uses lowerCamelCase) |
| `parameter-count` | defaulted parameters, initializers | `max` only | leave (swiftlint skips defaults; owner call) |
| `required-deinit` | an `actor` is reported, and called a class | none | report actors no longer, or keep them and say "type" in the message; owner decides |
| `unused-parameter` | ignored/expected (detekt) | none | keep; Swift uses `_` |
| `weak-cipher, weak-tls-protocol` | expert approval, legacy server | none | leave |

## Still reported, and known limits

**No security rule of the injection family takes an exception from this audit.** A value that the code restricts before a
sink (a list of allowed values, a test of its characters, a `switch` to literals, a string enum, a number conversion in
a text, an escaping call) is reported as in 0.14.1, although the rows above call these real false positives. Proofs of
this kind were written and then removed: a list of the places where a proof ends lost flows that 0.14.1 reports, and a
closed list of the steps from a value to a named sink needs its own design. This covers command, environment, header,
HTML, log, path, redirect, regex, SQL, SSRF, template, XML and XPath injection.

The other rows below stay reported, or are fixed only in part.

- `insecure-cookie`: `isSecure: false` on a call that is no cookie. An unknown callee can be a project's wrapper.
- `tls-verification-disabled`: a pin read through `SecTrustCopyCertificateChain`, held in a `var` or another file, or
  with the operands swapped.
- `weak-tls-protocol`, `weak-hash`, `weak-cipher`: a refusal with a compound condition or more than the `throw`.
- `extension-access-modifier` does not ask for `private extension`. The language accepts it, but it would widen private
  members to fileprivate.
- `variable-declaration-usage-distance` and `private-subject` read only `var`.
- `private-swiftui-state` does not see `@SwiftUI.State`.
- `incompatible-concurrency-annotation` does not see the members of a public extension or protocol.
- `accessibility-trait-for-button` is silenced by one trait anywhere in the container.
- `valid-ibinspectable`: `Optional<String>`.
- `duplicate-imports`: an explicit submodule.
- `redundant-discardable-let`: a result builder whose name does not end in `Builder`.
- `is-disjoint`: a rectangle held by `let a = CGRect(…)` with no written type.
- `variable-declaration-usage-distance`: only a declaration first used in the checked statement leaves the count.
- `discouraged-optional-boolean` (an override parameter, a get-only override) and `static-operator` (`~=` with a
  function and an `Int`) are right findings.
- `unneeded-throws-rethrows`: an override of one overload exempts every function of that name in the base class.
- `unneeded-escaping`: an autoclosure function of another file is not seen.

Where a fix is now silent and could be wrong:

- `empty-xctest-method` misses a test class whose superclass name does not end in `Test`, `Tests`, `TestCase` or `Spec`.
- `class-delegate-protocol` trusts a parent protocol whose name ends in `Delegate`.
- `superfluous-else`: a value-returning body that is only `if a { return x } else { call() }`.

## Found outside the documented exceptions (not fixed here)

These are not exceptions of a rule. They are listed for the owner and need their own issues.

- Fixed in this branch: the Swift parser gave a `syntax` error, which every rule reports, for an attribute after a
  modifier (`public @objc func`), a `#warning` or `#error` inside a type body, `case (let f as () -> T)?`, a value
  generic `<let n: Int>`, an `init` accessor and a file that starts with a byte order mark (not compiled here).
  Two more forms stay reported and are **not verified** as valid Swift: a function name in backticks that holds spaces,
  and an immediately applied closure after a line that ends in `;`. A number as a generic argument (`Buffer<4>`) was not
  looked at.
- Missed findings: `explicit-enum-raw-value` never reports an enum in which no case has a value; `mark` misses
  `//MARK:` without a space; `raw-value-for-camel-cased-codable-enum` misses a `String` enum with no raw value;
  `insecure-cookie` and `cookie-missing-secure` miss some spellings of an insecure cookie.
- `private-over-fileprivate` and `class-delegate-protocol` print the declaration with its spaces removed.

## The rules left out, compared with their counterparts (2026-12-31)

Only documentation was read, and for the security rules only the inputs AGENTS.md allows. The built binary ran each case with the rule selected.

| rule | source | exception | verdict |
|---|---|---|---|
| `assign-only-property` | periphery README | `Codable`, `Equatable`, `Hashable`, `@objc`, `@IBOutlet`, property wrappers | handled. The retain options are not defaults, and comment commands are suppressions |
| `cleartext-transport` | Android Lint InsecureBaseConfiguration | none; the check reads an Android XML file | none |
| `redundant-protocol` | periphery README | constraints, `some` and `any`, `where`, `is` and `as?`, `@objc`, extensions, public protocols | handled. A protocol that only a used protocol inherits is reported; not documented, rare, for #1421 |
| `redundant-public-accessibility` | periphery README | the declaration is part of the interface of the module; `--retain-public` for libraries | real false positive: a type that only the signature of a used public function or property exposes is reported, and `internal` would not compile; needs signature facts, for #1421. On the Swift corpus 81 of 160 findings have this shape (read by hand, not compiled; the corpus test does not run symbol rules, so none is labelled). The library option: taste |
