//! The contract of the rule catalog under `testdata/catalog` with the bundled rule definitions, the
//! pinned upstream lists and the pinned CWE list, and the format checks of the catalog reader of
//! `rule_reference`. Ported from the Java `RuleCatalogContractTest`, `RuleCatalogReaderTest`,
//! `RuleCatalogRejectionTest`, `CatalogStatusFilesTest`, `CatalogModelTest`, `SecurityCatalogTest`
//! and `UpstreamCoverageTest`.

use super::rule_reference::{
    Row, Status, TOOLS, UNLISTED_REASON, catalog, check_unique, definitions, pages, parse, parse_with,
    read, status_files, testdata,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::language::{all as all_languages, key};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};

const FIRST_STYLE_ISSUE: u32 = 283;
const LAST_STYLE_ISSUE: u32 = 301;
const FIRST_TOOL_ISSUE: u32 = 308;
const LAST_TOOL_ISSUE: u32 = 341;
/// Per-language issues split from the multi-language ones when the roadmaps were split.
const FIRST_SPLIT_ISSUE: u32 = 446;
const LAST_SPLIT_ISSUE: u32 = 453;
/// The C# rules that story C4 left planned.
const FIRST_CSHARP_ISSUE: u32 = 677;
const LAST_CSHARP_ISSUE: u32 = 680;
/// The Java rules that upstream tool upgrades added after the Java roadmaps closed.
const UPSTREAM_UPGRADE_ISSUE: u32 = 932;
/// Issues split out of roadmaps #455 and #457, the OpenAPI lint (#522) and breaking-change (#523)
/// rules, and the Rust rules that story R4 left planned (#681 types, #682 syntax, #683 Cargo.toml).
/// The issues of the security rows per language, #1084 to #1091 (epic #1092), and the rows that need
/// facts the per-file analysis does not have yet, #1230 to #1236 and #1247 (#1222).
const ENGINE_ISSUES: [u32; 27] = [
    462, 466, 522, 523, 538, 681, 682, 683, UPSTREAM_UPGRADE_ISSUE, 1084, 1085, 1086, 1087, 1088, 1089, 1090, 1091, 1230, 1231, 1232, 1233, 1234, 1235, 1236, 1247, 1276, 1281,
];

/// The bundled rules that belong to no preset, besides those of `presets/duplicates-dropped.txt`.
const OPT_IN_ONLY: [&str; 370] = [
    "ward:java/boolean-parameter",
    "ward:java/can-ignore-return-value-suggester",
    // ordering taste of Javadoc tags and links, with no defect behind it (#1222)
    "ward:java/javadoc-link-first-occurrence",
    "ward:java/javadoc-see-tag-order",
    "ward:java/javadoc-throws-order",
    // a null check written as ?.let and an indentation that matches no convention are taste, with no defect behind them (#1236)
    "ward:kotlin/use-let",
    "ward:kotlin/multiline-raw-string-indentation",
    // rules that report only the names the project lists in its own configuration, so no preset can enable them (#1220)
    "ward:javascript/no-restricted-globals",
    "ward:typescript/no-restricted-globals",
    // the clean matrix fixtures report them (#1259; the static lambda rule returned to strict with a C# 9 condition in #1233): a trailing comma is what a formatter writes after the last element of a multi-line array, a deinit is wanted on every class and no empty one is allowed, Nimble is a library a project may not use, an access level and a type on every declaration cannot be written in the SwiftPM manifest or an empty entry file of an app
    "ward:javascript/no-array-trailing-comma",
    "ward:kotlin/no-array-trailing-comma",
    "ward:swift/explicit-acl",
    "ward:swift/explicit-type-interface",
    "ward:swift/no-array-trailing-comma",
    "ward:swift/no-code-in-file",
    "ward:swift/prefer-nimble",
    "ward:swift/required-deinit",
    "ward:typescript/no-array-trailing-comma",
    // Kotlin rules left out of the presets because the corpus run shows them reporting idiomatic code (#1218)
    "ward:kotlin/class-data-abstraction-coupling",
    "ward:kotlin/double-mutability-for-collection",
    "ward:kotlin/illegal-block-tag",
    "ward:kotlin/k-doc-references-non-public-property",
    "ward:kotlin/kdoc",
    "ward:kotlin/method-overloading",
    "ward:kotlin/type-name",
    "ward:kotlin/function-name",
    "ward:kotlin/google-method-name",
    // rules of the TypeScript and JavaScript corpora (#1218) that report code the language requires or that no syntax can tell: a method that is installed or called on an object, a loop whose passes depend on each other, an own key named __proto__, the type of a function given by its context, a test whose assertion is a type, a dependency or file that a tool, a bundler or a computed name reaches
    "ward:javascript/knip-dev-dependencies",
    "ward:typescript/knip-dev-dependencies",
    "ward:javascript/knip-files",
    "ward:javascript/knip-dependencies",
    "ward:javascript/no-underscore-dangle",
    "ward:javascript/no-invalid-this",
    "ward:javascript/prefer-regex-literals",
    "ward:javascript/use-expect",
    "ward:typescript/func-name-matching",
    "ward:typescript/knip-enum-members",
    "ward:typescript/no-await-in-loop",
    "ward:typescript/no-extend-native",
    "ward:typescript/no-proto",
    "ward:typescript/no-template-curly-in-string",
    "ward:typescript/parameter-count",
    "ward:typescript/use-expect",
    "ward:typescript/use-unique-element-ids",
    // a null return after a call that always throws is reported, which the rule cannot see
    "ward:java/return-missing-nullable",
    // #1218: libraries report these where the shape is fixed by an interface, a protocol or a project convention, below the minimum of their preset
    "ward:python/variable-declaration-usage-distance",
    "ward:python/first-word-uncapitalized",
    "ward:python/while-used",
    "ward:python/type-check-without-type-error",
    "ward:python/misplaced-bare-raise",
    "ward:python/private-member-access",
    "ward:python/zip-without-explicit-strict",
    "ward:python/unused-async",
    "ward:python/math-constant",
    "ward:python/try-except-in-loop",
    "ward:python/unused-method",
    "ward:python/float-equality-comparison",
    "ward:python/unused-argument",
    // #1218: a test of a trait impl for the list names the type the rule asks to avoid
    "ward:rust/linkedlist",
    // pedantic, nursery and restriction rules of batch 20 that report idiomatic code or decide from names in one file
    "ward:rust/into-iter-without-iter",
    "ward:rust/iter-without-into-iter",
    "ward:rust/iter-with-drain",
    "ward:rust/missing-asserts-for-indexing",
    "ward:rust/same-name-method",
    "ward:rust/branches-sharing-code",
    // restriction, pedantic and nursery shapes that report idiomatic code or decide from a name alone
    "ward:rust/use-self",
    "ward:rust/semicolon-if-nothing-returned",
    "ward:rust/unnecessary-wraps",
    "ward:rust/unchecked-time-subtraction",
    "ward:rust/suboptimal-flops",
    "ward:rust/decimal-bitwise-operands",
    "ward:rust/clone-on-ref-ptr",
    "ward:rust/iter-over-hash-type",
    "ward:rust/lossy-float-literal",
    "ward:rust/implicit-hasher",
    "ward:rust/insecure-random",
    // use-tailwind-shorthand-classes suggests the size- class, which needs Tailwind 3.4 or later
    "ward:typescript/use-tailwind-shorthand-classes",
    "ward:javascript/use-tailwind-shorthand-classes",
    // use-simplified-logic-expression reports literal operands that simplify-boolean-expression, in the strict preset, already reports
    "ward:typescript/use-simplified-logic-expression",
    "ward:javascript/use-simplified-logic-expression",
    // empty-string-comparison reports the comparisons with "" that string-empty-literal, in the strict preset, also reports; null-guard-throw-helper needs .NET 6 or later
    "ward:csharp/empty-string-comparison",
    "ward:csharp/null-guard-throw-helper",
    "ward:csharp/utf8-string-literal",
    // parentheses-unnecessary asks to drop the parentheses that parentheses-precedence, in the strict preset, asks for; var-instead-of-explicit-type asks for var where target-typed-new, in the strict preset, asks for new()
    "ward:csharp/parentheses-unnecessary",
    "ward:csharp/var-instead-of-explicit-type",
    // string-comparison-kind asks for a StringComparison on every string call that has the overload, which string-search-without-comparison, in the strict preset, already asks for where the search is of a literal; uri-argument-passed-as-string asks for a Uri where a relative string address may be what the client resolves against its base address; literal-as-localized-argument reports every text written to the console, wanted or not in a tool that is not translated
    "ward:csharp/string-comparison-kind",
    "ward:csharp/uri-argument-passed-as-string",
    "ward:csharp/literal-as-localized-argument",
    // incorrect-blank-line-before-class asks for the blank line that blank-line-before-class, in the strict preset, forbids
    "ward:python/incorrect-blank-line-before-class",
    // the import and API rules of a project list its own modules and calls, so none is on until a ward-rules.toml gives the list
    "ward:python/banned-api",
    "ward:python/banned-import-alias",
    "ward:python/banned-import-from",
    "ward:python/banned-module-level-imports",
    "ward:python/illegal-import",
    "ward:python/missing-required-import",
    // restriction and heuristic rules that report idiomatic code or decide from a variable name alone
    "ward:rust/must-use-candidate",
    "ward:rust/significant-drop-tightening",
    "ward:rust/rest-pattern-accessible-field",
    "ward:rust/multiple-unsafe-ops-per-block",
    "ward:rust/non-zero-suggestions",
    "ward:rust/unused-async-trait-impl",
    "ward:rust/let-underscore-must-use",
    "ward:rust/unused-trait-names",
    "ward:rust/volatile-composites",
    "ward:rust/coerce-container-to-any",
    "ward:rust/assert-is-empty",
    "ward:rust/arithmetic-side-effects",
    "ward:rust/literal-string-with-formatting-args",
    "ward:rust/hard-coded-password",
    "ward:rust/hard-coded-secret",
    "ward:rust/missing-trait-methods",
    // no-implicit-globals reports the var declarations that no-var, in the strict preset, already reports
    "ward:typescript/no-implicit-globals",
    "ward:javascript/no-implicit-globals",
    // no-import-cycles reports the import cycles that knip-cycles, in the strict preset, reports
    "ward:typescript/no-import-cycles",
    "ward:javascript/no-import-cycles",
    // import-order sorts the imports by module name; custom-import-order, in the strict preset, puts packages before relative paths
    "ward:typescript/import-order",
    "ward:javascript/import-order",
    // annotation-on-same-line asks for the opposite layout of annotation-location, in the strict preset
    "ward:typescript/annotation-on-same-line",
    "ward:javascript/annotation-on-same-line",
    // unused-argument, in the standard and strict presets, already reports every unused argument of a function, method or lambda
    "ward:python/unused-function-argument",
    "ward:python/unused-method-argument",
    "ward:python/unused-class-method-argument",
    "ward:python/unused-static-method-argument",
    "ward:python/unused-lambda-argument",
    // avoid-nested-blocks reports the blocks that no-useless-lone-block-statements, in the standard and strict presets, reports when they declare nothing
    "ward:typescript/avoid-nested-blocks",
    "ward:javascript/avoid-nested-blocks",
    // array-trailing-comma requires the comma that no-array-trailing-comma, in the strict preset, forbids
    "ward:typescript/array-trailing-comma",
    "ward:javascript/array-trailing-comma",
    // inner-assignment reports the conditions that no-assign-in-expressions, in the standard and strict presets, already reports
    "ward:typescript/inner-assignment",
    "ward:javascript/inner-assignment",
    // no-static-only-class, in the standard and strict presets, already reports a class with only static members
    "ward:typescript/no-extraneous-class",
    // explicit-function-return-type, in the strict preset, already reports an exported function without a return type
    "ward:typescript/explicit-module-boundary-types",
    // the same file shape as no-empty-source, which the strict preset enables
    "ward:javascript/no-code-in-file",
    "ward:typescript/no-code-in-file",
    // the opposite of multi-line-summary-first-line, which the strict preset enables (rule-conflicts.txt)
    "ward:python/multi-line-summary-second-line",
    // the formatter puts every annotation on its own line
    "ward:java/annotation-on-same-line",
    "ward:kotlin/annotation-on-same-line",
    "ward:swift/annotation-on-same-line",
    // each of these asks for the opposite of a rule the strict preset of Swift enables, or in part of it (rule-conflicts.txt)
    "ward:swift/attributes",
    "ward:swift/contrasted-opening-brace",
    "ward:swift/extension-access-modifier",
    "ward:swift/object-literal",
    // declaring a variable near its use is the usual style, and PMD's quickstart omits it
    "ward:java/local-variable-declaration-should-be-at-start-of-block",
    // redundant-modifier reports the modifiers these two rules demand
    "ward:java/class-member-implied-modifier",
    "ward:java/interface-member-implied-modifier",
    // the formatter closes an array initializer on its own line, which array-trailing-comma wants
    "ward:java/no-array-trailing-comma",
    // the opposite of no-array-trailing-comma, which the strict preset of Swift enables
    "ward:swift/array-trailing-comma",
    "ward:kotlin/array-trailing-comma",
    // asks for the opposite of custom-import-order, which the strict preset of Kotlin enables
    "ward:kotlin/import-order",
    // unnecessary-constructor reports the constructor these two demand of a class without state
    "ward:java/at-least-one-constructor",
    "ward:java/missing-ctor",
    // final-parameters, final-local-variable and final-pattern-variable demand the final this rule reports
    "ward:java/unnecessary-final",
    // asks for one declaration statement per kind, which multiple-variable-declarations reports
    "ward:typescript/one-var",
    "ward:javascript/one-var",
    // a CommonJS project, which its package.json declares, cannot satisfy it; the rule cannot read the module system
    "ward:typescript/no-common-js",
    "ward:javascript/no-common-js",
    // call-super-in-constructor demands the super() call this rule forbids (#701)
    "ward:java/avoid-no-argument-super-constructor-call",
    // an Android-only compatibility rule must not run on every JVM project (#686)
    "ward:java/static-or-default-interface-method",
    // each of these asks for the opposite of a rule that a preset enables (rule-conflicts.txt), or repeats one
    "ward:rust/separated-literal-suffix",
    "ward:rust/pub-without-shorthand",
    // the same check as extra-unused-lifetimes, which the presets enable
    "ward:rust/unused-lifetimes",
    // restriction-style rules that report on much of Ward's own code (tests assert without messages, sibling impl blocks)
    "ward:rust/missing-assert-message",
    "ward:rust/multiple-inherent-impl",
    "ward:rust/single-use-lifetimes",
    // below the precision of its preset on the pinned corpora, and no root-cause fix yet (#1031)
    // below the precision of its preset on the pinned Swift corpora, and no sound syntax-only fix (#1218)
    // a bare `do` block is the only scope Swift has, and the rule reports every one
    "ward:swift/avoid-nested-blocks",
    // these need the type of an operand, a protocol requirement or an API signature that the syntax does not show
    "ward:swift/array-init",
    "ward:swift/async-without-await",
    "ward:swift/empty-count",
    "ward:swift/legacy-objc-type",
    "ward:swift/simplify-boolean-expression",
    "ward:swift/unavailable-function",
    "ward:swift/unused-parameter",
    "ward:swift/unused-setter-value",
    // a Task returned from a closure is not dropped, which only the type of the closure shows
    "ward:swift/unhandled-throwing-task",
    // whether an image is decorative depends on how another view uses it (a Label icon, a label style), which the file of the image does not show (#1031)
    "ward:swift/accessibility-label-for-image",
    // restriction rules that forbid a language feature Ward's own code and most Rust code use freely
    "ward:rust/question-mark-used",
    "ward:rust/try-err",
    "ward:rust/pub-use",
    "ward:rust/else-if-without-else",
    "ward:rust/unused-result-ok",
    "ward:rust/exhaustive-enums",
    // each of these asks for a written-out type where the compiler infers it, which the presets do not require
    "ward:rust/as-underscore",
    "ward:rust/as-pointer-underscore",
    // restriction rules that ask for one convention over another that both stay idiomatic, so a project opts in
    "ward:rust/create-dir",
    "ward:rust/map-err-ignore",
    "ward:rust/non-ascii-literal",
    "ward:rust/str-to-string",
    "ward:rust/empty-drop",
    // cipher block chaining is idiomatic when the message is authenticated apart from the cipher, which the shape cannot see
    "ward:rust/unauthenticated-cbc",
    "ward:rust/impl-trait-in-params",
    "ward:rust/error-impl-error",
    "ward:rust/big-endian-bytes",
    "ward:rust/little-endian-bytes",
    "ward:rust/host-endian-bytes",
    "ward:rust/format-push-string",
    "ward:rust/if-then-some-else-none",
    "ward:rust/needless-raw-strings",
    "ward:rust/map-with-unused-argument-over-ranges",
    "ward:rust/inline-asm-x86-att-syntax",
    "ward:rust/deref-by-slicing",
    // restriction rules that forbid a shape most Rust code uses freely
    "ward:rust/cfg-not-test",
    "ward:rust/ptr-offset-by-literal",
    "ward:rust/shadow-same",
    // restriction rules that forbid a shape most Rust code uses freely
    "ward:rust/as-conversions",
    "ward:rust/let-underscore-untyped",
    "ward:rust/string-add",
    // nursery rules whose fix depends on what the callee costs or what the fields hold
    "ward:rust/or-fun-call",
    "ward:rust/redundant-test-prefix",
    "ward:rust/derive-partial-eq-without-eq",
    // restriction rules about visibility and about panics and unwraps in functions that return a Result
    "ward:rust/exhaustive-structs",
    "ward:rust/field-scoped-visibility-modifiers",
    "ward:rust/partial-pub-fields",
    "ward:rust/panic-in-result-fn",
    "ward:rust/unwrap-in-result",
    "ward:rust/verbose-file-reads",
    // restriction rules about the import and path style of one project, and nursery rules that report idiomatic code
    "ward:rust/std-instead-of-core",
    "ward:rust/std-instead-of-alloc",
    "ward:rust/alloc-instead-of-core",
    "ward:rust/absolute-paths",
    "ward:rust/min-ident-chars",
    "ward:rust/pointer-format",
    "ward:rust/use-debug",
    "ward:rust/precedence-bits",
    "ward:rust/pathbuf-init-then-push",
    "ward:rust/imprecise-flops",
    "ward:rust/equatable-if-let",
    // restriction rules about indexing and the assembly syntax, which most code uses freely
    "ward:rust/indexing-slicing",
    "ward:rust/inline-asm-x86-intel-syntax",
    // the inlined format argument needs Rust 1.58, and older code writes the names after the string
    "ward:rust/uninlined-format-args",
    // restriction rules about the annotation of a typed let and the place of a block's semicolon, where either style is common
    "ward:rust/redundant-type-annotations",
    // the two rules ask for opposite places of the semicolon (rule-conflicts.txt)
    "ward:rust/semicolon-inside-block",
    "ward:rust/semicolon-outside-block",
    // restriction and nursery rules about operators, shadowing, visibility, test placement and wildcard arms, which most Rust code uses freely
    "ward:rust/default-trait-access",
    "ward:rust/modulo-arithmetic",
    "ward:rust/option-if-let-else",
    "ward:rust/redundant-closure-for-method-calls",
    "ward:rust/redundant-pub-crate",
    "ward:rust/shadow-reuse",
    "ward:rust/tests-outside-test-module",
    "ward:rust/wildcard-enum-match-arm",
    // pedantic and restriction rules about casts, arithmetic, slicing, inline attributes and doc sections, which most Rust code does not follow
    "ward:rust/cast-possible-truncation",
    "ward:rust/cast-possible-wrap",
    "ward:rust/cast-sign-loss",
    "ward:rust/cast-precision-loss",
    "ward:rust/float-arithmetic",
    "ward:rust/integer-division",
    "ward:rust/ptr-as-ptr",
    "ward:rust/string-slice",
    "ward:rust/missing-inline-in-public-items",
    "ward:rust/expl-impl-clone-on-copy",
    "ward:rust/missing-errors-doc",
    "ward:rust/missing-panics-doc",
    "ward:rust/unnecessary-safety-doc",
    "ward:rust/many-single-char-names",
    // pedantic, restriction and style rules about casts, literals, naming, docs and bounds, which most Rust code does not follow
    "ward:rust/tuple-array-conversions",
    "ward:rust/ptr-cast-constness",
    "ward:rust/same-length-and-capacity",
    "ward:rust/default-numeric-fallback",
    "ward:rust/checked-conversions",
    "ward:rust/implicit-return",
    "ward:rust/missing-docs-in-private-items",
    "ward:rust/copy-iterator",
    "ward:rust/inconsistent-struct-constructor",
    "ward:rust/struct-field-names",
    "ward:rust/module-name-repetitions",
    "ward:rust/inline-trait-bounds",
    "ward:rust/single-option-map",
    // restriction and pedantic rules about literals, division, loops, casts of functions and Unicode forms, which most Rust code does not follow
    "ward:rust/decimal-literal-representation",
    "ward:rust/integer-division-remainder-used",
    "ward:rust/infinite-loop",
    "ward:rust/float-cmp-const",
    "ward:rust/fn-to-numeric-cast-any",
    "ward:rust/unicode-not-nfc",
    // nursery and restriction rules that most Rust code does not follow: panics in From impls, deep blocks, and doc paragraphs without a period
    "ward:rust/fallible-impl-from",
    "ward:rust/doc-paragraphs-missing-punctuation",
    // restriction and pedantic rules of module layout, doc markup, names, call counts and macro commas, which most Rust code does not follow (#682)
    "ward:rust/mod-module-files",
    "ward:rust/self-named-module-files",
    "ward:rust/definition-in-module-root",
    "ward:rust/doc-markdown",
    "ward:rust/missing-fields-in-debug",
    "ward:rust/similar-names",
    "ward:rust/single-call-fn",
    "ward:rust/unnecessary-trailing-comma",
    // pedantic, restriction and nursery rules over doc links, lifetimes, evaluation order, recursion and names; out of the presets until a corpus run gives their precision (#681)
    "ward:rust/doc-link-code",
    "ward:rust/elidable-lifetime-names",
    "ward:rust/mixed-read-write-in-expression",
    "ward:rust/pattern-type-mismatch",
    "ward:rust/renamed-function-params",
    "ward:rust/self-only-used-in-recursion",
    "ward:rust/shadow-unrelated",
    "ward:rust/suspicious-operation-groupings",
    // opt-in C# rules of batch 6: expression-body layout, guard clauses that have a throw helper, culture and await-style preferences, and conditional rewrites
    "ward:csharp/accessor-expression-body",
    "ward:csharp/await-without-configure-await",
    "ward:csharp/constructor-expression-body",
    "ward:csharp/culture-sensitive-case-conversion",
    "ward:csharp/disposed-guard-throw-helper",
    "ward:csharp/empty-string-guard-throw-helper",
    "ward:csharp/if-else-assignment-conditional",
    "ward:csharp/if-else-return-conditional",
    "ward:csharp/indexer-expression-body",
    "ward:csharp/lambda-expression-body",
    "ward:csharp/lowercase-normalization",
    "ward:csharp/method-expression-body",
    "ward:csharp/out-of-range-guard-throw-helper",
    "ward:csharp/redundant-lambda",
    "ward:csharp/string-format-without-provider",
    // each repeats a strict rule in another phrasing: a header comment (SA1633) and the order of modifiers (SA1206)
    "ward:csharp/file-header-missing",
    "ward:csharp/modifiers-out-of-order",
    // a language feature newer than most projects (C# 12 primary constructors, C# 14 unbound generics in nameof) that the syntax cannot tell the project to have
    "ward:csharp/primary-constructor-preferred",
    "ward:csharp/unbound-generic-in-nameof",
    // a name that matches a reserved word of another .NET language: only a project that ships a library for several languages wants it
    "ward:csharp/identifier-matches-keyword",
    // a naming preference for structured log properties that Microsoft leaves off by default
    "ward:csharp/logging-placeholder-name-pascal-case",
    // IDE0058 is off by default: a fluent call such as Append or Add drops its value on purpose all through ordinary code
    "ward:csharp/unused-expression-value",
    // CA1014 and CA1017 are off by default: almost every assembly lacks CLSCompliant and ComVisible, and a project that does not ship to other languages or COM wants neither
    "ward:csharp/assembly-attribute-missing",
    // the corpus labels a false positive for each: a name the type checker does not know is a runtime global, and a file or binary is reached through a document or a process call the import graph does not read
    "ward:typescript/no-undef",
    "ward:typescript/knip-files",
    // Airflow 3 upgrade rules: they apply only to a project that uses Airflow, so no preset enables them
    "ward:python/airflow3-removal",
    "ward:python/airflow3-suggested-to-move-to-provider",
    "ward:python/airflow3-suggested-update",
    // taste: restricts a pattern that pytest allows, a mock target style, and a compile used once (#1222)
    "ward:python/pytest-fixture-autouse",
    // the taint cannot see that a query string method percent-encodes its text, so a preset would report an encoded value (#1235)
    "ward:python/html-injection",
    "ward:python/shared-clock-mock",
    "ward:python/unnecessary-regular-expression-compile",
    // Error Prone suggestions and noisy style checks that report no defect by themselves (#1222)
    "ward:java/annotate-format-method",
    "ward:java/default-locale",
    "ward:java/do-not-call-suggester",
    "ward:java/if-chain-to-switch",
    // Java rules on taste of style and documentation, or on an override that is common and legal, with no defect behind them (#1222)
    "ward:java/line-ending",
    "ward:java/javadoc-package",
    "ward:java/missing-javadoc-package",
    "ward:java/javadoc-variable",
    "ward:java/prefer-code-or-snippet-javadoc-inline-tag",
    "ward:java/prefer-literal-javadoc-inline-tag",
    "ward:java/iaom-do-not-increase-method-accessibility",
    "ward:java/require-this",
    // Error Prone rows that repeat the check of a preset rule under another category (#1222, errorprone B)
    "ward:java/missing-cases-in-enum-switch",
    // configured lists, framework taste and rules of one library of the TypeScript and JavaScript catalog (#1222)
    "ward:typescript/sort-keys-in-type-decorator",
    "ward:typescript/no-js-restricted-properties",
    "ward:javascript/no-js-restricted-properties",
    "ward:typescript/no-restricted-elements",
    "ward:javascript/no-restricted-elements",
    "ward:typescript/use-better-dom-traversing",
    "ward:javascript/use-better-dom-traversing",
    "ward:typescript/use-react-function-component-definition",
    "ward:javascript/use-react-function-component-definition",
    "ward:typescript/use-react-naming-convention",
    "ward:javascript/use-react-naming-convention",
    "ward:typescript/use-react-native-platform-components",
    "ward:javascript/use-react-native-platform-components",
    "ward:typescript/use-svelte-kit-rune-imports",
    "ward:javascript/use-svelte-kit-rune-imports",
    "ward:typescript/use-vue-base-import",
    "ward:javascript/use-vue-base-import",
    "ward:typescript/illegal-import",
    "ward:javascript/illegal-import",
    "ward:typescript/use-consistent-member-accessibility",
    // Fast Refresh taste of one library, with a configured list of names (#1222)
    "ward:typescript/use-component-export-only-modules",
    "ward:javascript/use-component-export-only-modules",
    // style and taste rules on types, with no defect behind them, and a rule that needs the project's own list of types (#1230)
    "ward:java/list-remove-ambiguous",
    "ward:java/unnecessary-boxed-assignment",
    "ward:java/use-enum-switch",
    "ward:java/discouraged-hash-key",
    // Java suggestions about one class that report no defect by themselves, and a signature rule with no preset (#1231)
    "ward:java/exposed-private-type",
    "ward:java/field-can-be-local",
    "ward:java/immutable-set-for-contains",
    "ward:java/inconsistent-overloads",
    "ward:java/initialize-inline",
    "ward:java/method-can-be-static",
    "ward:java/parameter-comment",
    // the rule does not read the {:?} format specifier, which escapes line breaks, so it is opt-in (#1235)
    "ward:rust/log-forging",
];

const SECURITY_PAGE: &str = "security";
const CWE_LIST: &str = "catalog/security/cwe-5.0.txt";
const OUT_OF_SCOPE: &str = "-out-of-scope.toml";

fn planned_issue(status: &Status) -> Option<u32> {
    match status {
        Status::Planned(issue) => Some(issue[1..].parse().expect("issue number")),
        _ => None,
    }
}

fn roadmap_issue(number: u32) -> bool {
    (FIRST_STYLE_ISSUE..=LAST_STYLE_ISSUE).contains(&number)
        || (FIRST_TOOL_ISSUE..=LAST_TOOL_ISSUE).contains(&number)
        || (FIRST_SPLIT_ISSUE..=LAST_SPLIT_ISSUE).contains(&number)
        || (FIRST_CSHARP_ISSUE..=LAST_CSHARP_ISSUE).contains(&number)
        || ENGINE_ISSUES.contains(&number)
}

fn implemented(status: &Status) -> bool {
    *status == Status::Implemented
}

fn planned(status: &Status) -> bool {
    matches!(status, Status::Planned(_))
}

fn opt_in_only() -> BTreeSet<String> {
    let mut ids: BTreeSet<String> = OPT_IN_ONLY.iter().map(|id| (*id).to_owned()).collect();
    let dropped = read(&testdata().join("presets/duplicates-dropped.txt"));
    ids.extend(
        dropped
            .lines()
            .filter(|line| line.starts_with("ward:"))
            .map(|line| line.split(" | ").next().unwrap_or(line).to_owned()),
    );
    ids
}

fn extension(language: AnalysisLanguage) -> &'static str {
    match language {
        AnalysisLanguage::Java => "java",
        AnalysisLanguage::Kotlin => "kt",
        AnalysisLanguage::TypeScript => "ts",
        AnalysisLanguage::JavaScript => "js",
        AnalysisLanguage::Python => "py",
        AnalysisLanguage::Swift => "swift",
        AnalysisLanguage::Rust => "rs",
        AnalysisLanguage::CSharp => "cs",
        AnalysisLanguage::OpenApi => "yaml",
        AnalysisLanguage::Android => "xml",
    }
}

/// Whether `directory` holds the `<base>` source: any extension for a text rule, `.tsx` or `.d.ts`
/// as well as `.ts` for TypeScript, the language's extension otherwise.
fn has_source(directory: &Path, base: &str, language: Option<AnalysisLanguage>) -> bool {
    match language {
        None => fs::read_dir(directory).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with(&format!("{base}.")))
        }),
        Some(AnalysisLanguage::TypeScript) => ["ts", "tsx", "d.ts"]
            .iter()
            .any(|ext| directory.join(format!("{base}.{ext}")).is_file()),
        Some(language) => directory.join(format!("{base}.{}", extension(language))).is_file(),
    }
}

/// Whether the fixture directory holds the default violating and passing sources and `expected.txt`.
fn fixtures_complete(directory: &Path, language: Option<AnalysisLanguage>) -> bool {
    has_source(directory, "violating", language)
        && has_source(directory, "passing", language)
        && directory.join("expected.txt").is_file()
}

fn fixture_directory(row: &Row, language: AnalysisLanguage) -> PathBuf {
    let id = row.id_for(language);
    let name = id.rsplit('/').next().unwrap_or(&id);
    testdata().join("rules").join(key(language)).join(name)
}

#[test]
fn every_rule_definition_that_ships_belongs_to_exactly_one_implemented_row() {
    let rows = catalog();
    let mut owners: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for row in rows.iter().filter(|row| !row.breaking()) {
        for id in row.implemented_ids() {
            owners.entry(id).or_default().push(&row.name);
        }
    }
    let definitions = definitions();
    let ids: BTreeSet<&str> = definitions.iter().map(RuleDefinition::id).collect();
    let mut problems: Vec<String> = definitions
        .iter()
        .filter(|rule| owners.get(rule.id()).map_or(0, Vec::len) != 1)
        .map(|rule| format!("{} is in rows {:?}", rule.id(), owners.get(rule.id())))
        .collect();
    problems.extend(
        owners
            .keys()
            .filter(|id| !ids.contains(id.as_str()))
            .map(|id| format!("{id} is implemented without a rule definition")),
    );
    assert!(problems.is_empty(), "{problems:#?}");
}

/// What is wrong with the rule of a `text` row: it is a secret rule in no preset, with fixtures.
fn secret_row_problems(row: &Row, rule: &RuleDefinition) -> Vec<String> {
    let mut problems = Vec::new();
    if rule.category() != "secrets" || !rule.presets().is_empty() {
        problems.push(format!("{} must be of category secrets in no preset", rule.id()));
    }
    if !fixtures_complete(&testdata().join("rules/secrets").join(&row.name), None) {
        problems.push(format!("{} has incomplete fixtures", rule.id()));
    }
    problems
}

/// What is wrong with the rule an implemented row has for `language`.
fn rule_problems(row: &Row, language: AnalysisLanguage, rule: &RuleDefinition, opt_in_only: &BTreeSet<String>, reference: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if rule.category().trim().is_empty() {
        problems.push(format!("{} has no category", rule.id()));
    }
    if !row.category.is_empty() && row.category != rule.category() {
        problems.push(format!("row {} has category {}, its rule {}", row.name, row.category, rule.category()));
    }
    if !opt_in_only.contains(rule.id()) && rule.presets().is_empty() {
        problems.push(format!("{} is in no preset", rule.id()));
    }
    if !fixtures_complete(&fixture_directory(row, language), Some(language)) {
        problems.push(format!("{} has incomplete fixtures", rule.id()));
    }
    if !reference.contains(&format!("`{}`", rule.id())) {
        problems.push(format!("{} has no reference entry", rule.id()));
    }
    problems
}

#[test]
fn every_implemented_pair_has_a_category_presets_fixtures_and_a_reference_entry() {
    let rows = catalog();
    let definitions = definitions();
    let reference: String = pages(&rows, &definitions).into_iter().map(|(_, text)| text).collect();
    let by_id: BTreeMap<&str, &RuleDefinition> =
        definitions.iter().map(|rule| (rule.id(), rule)).collect();
    let opt_in_only = opt_in_only();
    let mut problems = Vec::new();
    for row in rows.iter().filter(|row| !row.breaking()) {
        if row.text.is_some() {
            problems.extend(secret_row_problems(row, by_id[row.text_id().as_str()]));
        }
        for language in row.languages(implemented) {
            problems.extend(rule_problems(row, language, by_id[row.id_for(language).as_str()], &opt_in_only, &reference));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_eslint_counterpart_of_an_implemented_script_rule_is_honored_for_project_suppressions() {
    use crate::domain::project_suppression::eslint_mirrors;
    let mut problems = Vec::new();
    for row in catalog() {
        let eslint_rules = ["eslint", "typescript-eslint"].into_iter().filter_map(|tool| row.counterparts.get(tool)).flatten();
        for eslint in eslint_rules {
            for language in [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript] {
                if matches!(row.status(language), Status::Implemented) && !eslint_mirrors(eslint, &row.id_for(language)) {
                    problems.push(format!("{eslint} is not mirrored by {}: add it to RENAMED of project_suppression.rs", row.id_for(language)));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_planned_pair_names_an_issue_of_a_roadmap() {
    let mut problems = Vec::new();
    for row in catalog() {
        for language in row.languages(planned) {
            let issue = planned_issue(row.status(language)).expect("planned");
            if !roadmap_issue(issue) {
                problems.push(format!("{} in {} names #{issue}", row.name, key(language)));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_planned_pair_has_no_rule_definition_yet() {
    let definitions = definitions();
    let ids: BTreeSet<&str> = definitions.iter().map(RuleDefinition::id).collect();
    let shipped: Vec<String> = catalog()
        .iter()
        .flat_map(|row| row.languages(planned).into_iter().map(|language| row.id_for(language)))
        .filter(|id| ids.contains(id.as_str()))
        .collect();
    assert!(shipped.is_empty(), "planned but shipped: {shipped:#?}");
}

#[test]
fn every_row_without_an_implemented_rule_has_a_category_and_a_planned_language() {
    let problems: Vec<String> = catalog()
        .iter()
        .filter(|row| !row.breaking() && row.text.is_none() && row.languages(implemented).is_empty())
        .filter(|row| row.category.trim().is_empty() || row.languages(planned).is_empty())
        .map(|row| row.name.clone())
        .collect();
    assert!(problems.is_empty(), "rows without category or planned language: {problems:#?}");
}

#[test]
fn a_planned_row_generated_from_a_checkstyle_check_goes_to_a_style_issue() {
    let mut problems = Vec::new();
    for row in catalog().iter().filter(|row| row.counterparts.contains_key("checkstyle")) {
        for language in row.languages(planned) {
            let issue = planned_issue(row.status(language)).expect("planned");
            if issue != UPSTREAM_UPGRADE_ISSUE && !(FIRST_STYLE_ISSUE..=LAST_STYLE_ISSUE).contains(&issue) {
                problems.push(format!("{} in {} names #{issue}", row.name, key(language)));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_catalog_covers_every_engine_language_somewhere() {
    let rows = catalog();
    for language in all_languages() {
        assert!(
            rows.iter().any(|row| implemented(row.status(language))),
            "no implemented rule in {}",
            key(language)
        );
    }
}

// The catalog format, from RuleCatalogReaderTest.

const VALID: &str = r##"
[[rule]]
name = "method-length"
category = "sizes"
presets = ["standard", "strict"]
status = { java = "planned", kotlin = "implemented", python = "not-applicable" }
issues = { java = "#284" }
not-applicable = { python = "no methods" }
ids = { kotlin = "ward:kotlin/function-length" }
checkstyle = ["MethodLength"]
eslint = ["max-lines-per-function"]
"##;

#[test]
fn a_row_gives_its_status_ids_presets_and_counterparts() {
    let rows = parse("test.toml", VALID);
    let row = &rows[0];
    assert_eq!(row.name, "method-length");
    assert_eq!(row.category, "sizes");
    assert_eq!(row.presets, BTreeSet::from([RulePreset::Standard, RulePreset::Strict]));
    assert_eq!(*row.status(AnalysisLanguage::Java), Status::Planned("#284".to_owned()));
    assert_eq!(row.reason(AnalysisLanguage::Python), "no methods");
    assert_eq!(row.languages(implemented), vec![AnalysisLanguage::Kotlin]);
    assert_eq!(row.id_for(AnalysisLanguage::Kotlin), "ward:kotlin/function-length");
    assert_eq!(row.id_for(AnalysisLanguage::Java), "ward:java/method-length");
    assert_eq!(row.counterparts["checkstyle"], vec!["MethodLength".to_owned()]);
    assert_eq!(row.page, "test");
}

#[test]
fn a_language_that_a_row_omits_does_not_apply() {
    let rows = parse("test.toml", VALID);
    assert_eq!(*rows[0].status(AnalysisLanguage::Swift), Status::NotApplicable);
    assert_eq!(rows[0].reason(AnalysisLanguage::Swift), UNLISTED_REASON);
    assert_eq!(
        rows[0].languages(|status| *status == Status::NotApplicable),
        vec![
            AnalysisLanguage::TypeScript,
            AnalysisLanguage::JavaScript,
            AnalysisLanguage::Python,
            AnalysisLanguage::Swift,
            AnalysisLanguage::Rust,
            AnalysisLanguage::CSharp,
            AnalysisLanguage::OpenApi,
            AnalysisLanguage::Android,
        ]
    );
}

#[test]
fn the_shipped_catalog_loads_every_row_and_finds_rows_by_name() {
    let headers: usize = read(&testdata().join("catalog/files.txt"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|stem| {
            read(&testdata().join(format!("catalog/{stem}.toml")))
                .lines()
                .filter(|line| line.trim() == "[[rule]]")
                .count()
        })
        .sum();
    let rows = catalog();
    assert_eq!(rows.len(), headers);
    assert!(rows.iter().any(|row| row.name == "method-length"));
    assert!(!rows.iter().any(|row| row.name == "no-such-rule"));
}

#[test]
fn every_tool_of_the_roadmaps_is_listed_once() {
    let tools: BTreeSet<&str> = TOOLS.iter().map(|(tool, _)| *tool).collect();
    assert_eq!(tools.len(), TOOLS.len());
}

// What makes a row or a catalog unusable, from RuleCatalogRejectionTest and CatalogModelTest.

#[test]
#[should_panic(expected = "a planned rule must name its issue")]
fn a_planned_row_without_an_issue_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\ncategory = \"c\"\nstatus = { java = \"planned\" }\n");
}

#[test]
#[should_panic(expected = "a planned rule must name its issue")]
fn a_planned_row_whose_issue_is_not_a_number_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"planned\" }\nissues = { java = \"12\" }\n");
}

#[test]
#[should_panic(expected = "a not-applicable rule must give a reason")]
fn a_not_applicable_row_without_a_reason_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"not-applicable\" }\n");
}

#[test]
#[should_panic(expected = "a not-applicable rule must give a reason")]
fn a_not_applicable_row_with_a_blank_reason_fails() {
    parse(
        "test.toml",
        "[[rule]]\nname = \"x\"\nstatus = { java = \"not-applicable\" }\nnot-applicable = { java = \" \" }\n",
    );
}

#[test]
#[should_panic(expected = "only a not-applicable rule gives a reason")]
fn a_planned_row_with_a_reason_fails() {
    parse(
        "test.toml",
        "[[rule]]\nname = \"x\"\nstatus = { java = \"planned\" }\nissues = { java = \"#1\" }\nnot-applicable = { java = \"why\" }\n",
    );
}

#[test]
#[should_panic(expected = "only a planned rule names an issue")]
fn an_implemented_row_that_names_an_issue_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"implemented\" }\nissues = { java = \"#1\" }\n");
}

#[test]
#[should_panic(expected = "'issues' names kotlin with no status")]
fn an_issue_for_a_language_without_a_status_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"implemented\" }\nissues = { kotlin = \"#1\" }\n");
}

#[test]
#[should_panic(expected = "unknown status for java")]
fn an_unknown_status_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { java = \"done\" }\n");
}

#[test]
#[should_panic(expected = "not an engine language")]
fn an_unknown_language_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nstatus = { cobol = \"planned\" }\n");
}

#[test]
#[should_panic(expected = "unknown key 'sonar'")]
fn a_counterpart_of_an_unknown_tool_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nsonar = [\"S1\"]\n");
}

#[test]
#[should_panic(expected = "is not standard or strict")]
fn an_unknown_preset_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\npresets = [\"loose\"]\n");
}

#[test]
#[should_panic(expected = "must be lower-case words")]
fn a_bad_name_fails() {
    parse("test.toml", "[[rule]]\nname = \"Bad_Name\"\n");
}

#[test]
#[should_panic(expected = "must be ward:java/<name>")]
fn an_id_of_another_language_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nids = { java = \"ward:kotlin/x\" }\n");
}

#[test]
#[should_panic(expected = "'name' must be a non-blank string")]
fn a_blank_name_fails() {
    parse("test.toml", "[[rule]]\nname = \"\"\n");
}

#[test]
#[should_panic(expected = "is not valid TOML")]
fn an_invalid_file_fails() {
    parse("test.toml", "[[rule]\n");
}

#[test]
#[should_panic(expected = "must be a list of strings")]
fn a_counterpart_that_is_not_a_list_fails() {
    parse("test.toml", "[[rule]]\nname = \"x\"\neslint = \"max-len\"\n");
}

const PLANNED_ROW: &str = "[[rule]]\nname = \"method-length\"\ncategory = \"sizes\"\nstatus = { java = \"planned\" }\nissues = { java = \"#284\" }\ncheckstyle = [\"MethodLength\"]\n";

#[test]
#[should_panic(expected = "Rule name 'method-length' is in the catalog twice")]
fn two_rows_with_the_same_name_fail() {
    check_unique(&parse("test.toml", &format!("{PLANNED_ROW}\n{PLANNED_ROW}")));
}

#[test]
#[should_panic(expected = "The checkstyle rule 'MethodLength' is in the catalog twice")]
fn two_rows_with_the_same_upstream_rule_fail() {
    let text = format!("{PLANNED_ROW}\n[[rule]]\nname = \"other\"\ncheckstyle = [\"MethodLength\"]\n");
    check_unique(&parse("test.toml", &text));
}

// The status files, from CatalogStatusFilesTest.

fn entry(status: &str, issue: &str) -> (String, String) {
    (status.to_owned(), issue.to_owned())
}

fn with_statuses(row: &str, statuses: &[(AnalysisLanguage, (String, String))]) -> Vec<Row> {
    let external = BTreeMap::from([("x".to_owned(), statuses.iter().cloned().collect())]);
    parse_with("test.toml", &format!("[[rule]]\nname = \"x\"\n{row}\n"), &external, &BTreeMap::new())
}

#[test]
fn status_files_give_the_status_of_each_language() {
    let rows = with_statuses(
        "not-applicable = { swift = \"no\" }",
        &[
            (AnalysisLanguage::Java, entry("implemented", "")),
            (AnalysisLanguage::Python, entry("planned", "#12")),
            (AnalysisLanguage::Swift, entry("not-applicable", "")),
        ],
    );
    assert_eq!(*rows[0].status(AnalysisLanguage::Java), Status::Implemented);
    assert_eq!(*rows[0].status(AnalysisLanguage::Python), Status::Planned("#12".to_owned()));
    assert_eq!(rows[0].reason(AnalysisLanguage::Swift), "no");
}

#[test]
#[should_panic(expected = "the status of java is in the row and in a status file")]
fn a_language_in_the_row_and_in_a_status_file_is_rejected() {
    with_statuses("status = { java = \"implemented\" }", &[(AnalysisLanguage::Java, entry("implemented", ""))]);
}

#[test]
#[should_panic(expected = "'not-applicable' names swift with no status")]
fn a_reason_for_a_language_without_status_is_rejected() {
    with_statuses("not-applicable = { swift = \"no\" }", &[(AnalysisLanguage::Java, entry("implemented", ""))]);
}

#[test]
#[should_panic(expected = "has no row 'missing' but a status file names it")]
fn a_status_file_that_names_an_unknown_row_is_rejected() {
    let external = BTreeMap::from([(
        "missing".to_owned(),
        BTreeMap::from([(AnalysisLanguage::Java, entry("implemented", ""))]),
    )]);
    parse_with("test.toml", PLANNED_ROW, &external, &BTreeMap::new());
}

#[test]
#[should_panic(expected = "'scope' must be \"text\" and the row needs a status")]
fn a_text_row_without_a_text_status_is_rejected() {
    parse("test.toml", "[[rule]]\nname = \"x\"\nscope = \"text\"\n");
}

#[test]
fn a_missing_status_file_says_nothing() {
    assert!(status_files("no-such-catalog-file").is_empty());
}

#[test]
fn the_status_files_of_a_catalog_file_are_read() {
    let statuses = status_files("checkstyle-sizes");
    assert_eq!(statuses["file-length"][&AnalysisLanguage::Java], entry("implemented", ""));
}

// The security catalog, from SecurityCatalogTest.

fn pinned_cwe_ids() -> BTreeSet<String> {
    read(&testdata().join(CWE_LIST))
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split('\t').next().unwrap_or(line).to_owned())
        .collect()
}

/// What is wrong with the security rows and with the rules of category security.
fn security_problems(rows: &[Row], cwe_ids: &BTreeSet<String>, rules: &[RuleDefinition]) -> Vec<String> {
    let mut problems = Vec::new();
    for row in rows.iter().filter(|row| row.page == SECURITY_PAGE) {
        if row.cwe.is_empty() {
            problems.push(format!("row {} has no cwe", row.name));
        }
        if row.sources.is_empty() {
            problems.push(format!("row {} has no sources", row.name));
        }
        problems.extend(
            row.cwe
                .iter()
                .filter(|id| !cwe_ids.contains(*id))
                .map(|id| format!("row {} names {id}, which is not in the pinned list", row.name)),
        );
        problems.extend(
            row.sources
                .iter()
                .filter(|source| !source.starts_with("https://"))
                .map(|source| format!("row {} has a source that is not an https URL: {source}", row.name)),
        );
    }
    let owned: BTreeSet<String> = rows.iter().flat_map(Row::implemented_ids).collect();
    problems.extend(
        rules
            .iter()
            .filter(|rule| rule.category() == "security" && !owned.contains(rule.id()))
            .map(|rule| format!("rule {} has no catalog row", rule.id())),
    );
    problems
}

/// The security rows that lack a status line (a row, status file or not-applicable entry) in a language
/// whose source or manifests Ward analyses; an omitted language would otherwise read as not applicable.
fn security_status_problems(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.page == SECURITY_PAGE)
        .flat_map(|row| {
            all_languages()
                .into_iter()
                .filter(|language| *language != AnalysisLanguage::OpenApi && !row.statuses.contains_key(language))
                .map(|language| format!("row {} has no status line in {}", row.name, key(language)))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_security_row_has_a_status_line_in_every_analysed_language() {
    let problems = security_status_problems(&catalog());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_security_row_without_a_status_line_in_a_language_is_rejected() {
    let rows = parse(
        "catalog/security.toml",
        "[[rule]]\nname = \"xss\"\nstatus = { java = \"implemented\" }\n",
    );
    let problems = security_status_problems(&rows);
    assert!(problems.contains(&"row xss has no status line in python".to_owned()));
    assert!(!problems.iter().any(|problem| problem.ends_with("in java") || problem.ends_with("in openapi")));
}

fn security_row(source: &str, cwe: &str, sources: &str) -> Vec<Row> {
    parse(source, &format!("[[rule]]\nname = \"xss\"\nstatus = {{ java = \"implemented\" }}\ncwe = [{cwe}]\nsources = [{sources}]\n"))
}

fn two_cwe_ids() -> BTreeSet<String> {
    BTreeSet::from(["CWE-79".to_owned(), "CWE-89".to_owned()])
}

#[test]
fn the_catalog_satisfies_every_security_condition() {
    let problems = security_problems(&catalog(), &pinned_cwe_ids(), &definitions());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_security_row_without_cwe_or_sources_is_rejected() {
    let rows = security_row("catalog/security.toml", "", "");
    assert_eq!(security_problems(&rows, &two_cwe_ids(), &[]), ["row xss has no cwe", "row xss has no sources"]);
}

#[test]
fn a_cwe_id_outside_the_pinned_list_is_rejected() {
    let rows = security_row("catalog/security.toml", "\"CWE-79\", \"CWE-99999\"", "\"https://x\"");
    assert_eq!(
        security_problems(&rows, &two_cwe_ids(), &[]),
        ["row xss names CWE-99999, which is not in the pinned list"]
    );
}

#[test]
fn a_source_that_is_not_an_https_url_is_rejected() {
    let rows = security_row("catalog/security.toml", "\"CWE-79\"", "\"notes.txt\"");
    assert_eq!(
        security_problems(&rows, &two_cwe_ids(), &[]),
        ["row xss has a source that is not an https URL: notes.txt"]
    );
}

#[test]
fn a_row_of_another_file_needs_no_cwe() {
    let rows = security_row("catalog/pmd.toml", "", "");
    assert!(security_problems(&rows, &two_cwe_ids(), &[]).is_empty());
}

#[test]
fn a_security_rule_without_a_row_is_rejected() {
    let orphan = definitions().into_iter().find(|rule| rule.category() == "security").expect("a security rule");
    assert_eq!(
        security_problems(&[], &two_cwe_ids(), std::slice::from_ref(&orphan)),
        [format!("rule {} has no catalog row", orphan.id())]
    );
}

// The pinned upstream lists, from UpstreamCoverageTest.

/// The files of `catalog/upstream`, sorted by name, without the Semgrep-derived ones.
fn upstream_files() -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = fs::read_dir(testdata().join("catalog/upstream"))
        .expect("upstream lists")
        .map(|entry| entry.expect("entry"))
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        // clean-room: never open a file derived from a Semgrep rule
        .filter(|(name, _)| !name.contains("semgrep"))
        .collect();
    files.sort();
    files
}

/// The tool of a pinned list `<tool>-<version>.txt`.
fn pinned_tool(name: &str) -> Option<&str> {
    let (tool, version) = name.strip_suffix(".txt")?.rsplit_once('-')?;
    let pinned = version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    pinned.then_some(tool)
}

/// The pinned list of each tool: its header lines and its rule ids.
fn pinned_lists() -> BTreeMap<String, (Vec<String>, BTreeSet<String>)> {
    upstream_files()
        .into_iter()
        .filter_map(|(name, path)| {
            let tool = pinned_tool(&name)?.to_owned();
            let text = read(&path);
            let header = text.lines().filter(|line| line.starts_with('#')).map(str::to_owned).collect();
            let ids = text
                .lines()
                .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
                .map(|line| line.split('\t').next().unwrap_or(line).to_owned())
                .collect();
            Some((tool, (header, ids)))
        })
        .collect()
}

fn pinned() -> BTreeMap<String, BTreeSet<String>> {
    pinned_lists().into_iter().map(|(tool, (_, ids))| (tool, ids)).collect()
}

/// The out-of-scope rules of each tool, each with its reason.
fn out_of_scope() -> BTreeMap<String, BTreeMap<String, String>> {
    upstream_files()
        .into_iter()
        .filter_map(|(name, path)| {
            let tool = name.strip_suffix(OUT_OF_SCOPE)?.to_owned();
            let toml: Table = read(&path).parse().unwrap_or_else(|error| panic!("{name} is not valid TOML: {error}"));
            let mut reasons = BTreeMap::new();
            for group in toml.get("group").and_then(Value::as_array).into_iter().flatten() {
                let reason = group.get("reason").and_then(Value::as_str).unwrap_or_default();
                for rule in group.get("rules").and_then(Value::as_array).into_iter().flatten() {
                    reasons.insert(rule.as_str().unwrap_or_default().to_owned(), reason.to_owned());
                }
            }
            Some((tool, reasons))
        })
        .collect()
}

/// Every pinned rule must be in exactly one row or out of scope with a reason, and every rule a row
/// or an out-of-scope file names must be pinned.
fn upstream_problems(
    rows: &[Row],
    pinned: &BTreeMap<String, BTreeSet<String>>,
    out_of_scope: &BTreeMap<String, BTreeMap<String, String>>,
) -> Vec<String> {
    let empty = BTreeMap::new();
    let mut problems = Vec::new();
    for (tool, rules) in pinned {
        let mapped: BTreeSet<&String> = rows.iter().filter_map(|row| row.counterparts.get(tool)).flatten().collect();
        let excluded = out_of_scope.get(tool).unwrap_or(&empty);
        for rule in rules {
            match (mapped.contains(rule), excluded.contains_key(rule)) {
                (false, false) => problems.push(format!("{tool} rule '{rule}' is neither in a catalog row nor out of scope")),
                (true, true) => problems.push(format!("{tool} rule '{rule}' is in a catalog row and out of scope")),
                _ => {}
            }
        }
        for row in rows {
            for rule in row.counterparts.get(tool).into_iter().flatten().filter(|rule| !rules.contains(*rule)) {
                problems.push(format!("row '{}' names the {tool} rule '{rule}', which is not in the pinned list", row.name));
            }
        }
        for (rule, reason) in excluded {
            if !rules.contains(rule) {
                problems.push(format!("{tool} out-of-scope rule '{rule}' is not in the pinned list"));
            }
            if reason.trim().is_empty() {
                problems.push(format!("{tool} out-of-scope rule '{rule}' has no reason"));
            }
        }
    }
    problems
}

const UPSTREAM_ROWS: &str = "[[rule]]\nname = \"method-length\"\ncategory = \"sizes\"\nstatus = { java = \"planned\" }\nissues = { java = \"#284\" }\ncheckstyle = [\"MethodLength\"]\nruff = [\"PLR0915\"]\n";

fn upstream_rows() -> Vec<Row> {
    let rows = parse("test.toml", UPSTREAM_ROWS);
    check_unique(&rows);
    rows
}

fn tool_rules(tool: &str, rules: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    BTreeMap::from([(tool.to_owned(), rules.iter().map(|rule| (*rule).to_owned()).collect())])
}

fn reasons(tool: &str, rule: &str, reason: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([(tool.to_owned(), BTreeMap::from([(rule.to_owned(), reason.to_owned())]))])
}

#[test]
fn every_pinned_rule_of_every_tool_is_classified() {
    let problems = upstream_problems(&catalog(), &pinned(), &out_of_scope());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_tool_of_the_roadmaps_has_a_pinned_list() {
    let pinned = pinned();
    let missing: Vec<&str> = TOOLS.iter().map(|(tool, _)| *tool).filter(|tool| !pinned.contains_key(*tool)).collect();
    assert!(missing.is_empty(), "tools without a pinned list: {missing:?}");
}

#[test]
fn every_pinned_list_names_its_generating_command() {
    for (tool, (header, _)) in pinned_lists() {
        assert!(
            header.iter().any(|line| line.contains("Generated") || line.contains("generated")),
            "the pinned list of {tool} does not name its generating command"
        );
    }
}

#[test]
fn a_checkstyle_check_that_is_neither_mapped_nor_excluded_fails_and_is_named() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("checkstyle", &["MethodLength", "NewCheck"]), &BTreeMap::new());
    assert_eq!(problems, ["checkstyle rule 'NewCheck' is neither in a catalog row nor out of scope"]);
}

#[test]
fn a_ruff_rule_missing_from_the_pinned_list_fails_and_names_the_row_and_the_rule() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("ruff", &["PLR0913"]), &BTreeMap::new());
    assert!(problems.contains(&"row 'method-length' names the ruff rule 'PLR0915', which is not in the pinned list".to_owned()));
    assert!(problems.contains(&"ruff rule 'PLR0913' is neither in a catalog row nor out of scope".to_owned()));
}

#[test]
fn a_rule_in_a_row_and_in_the_out_of_scope_file_fails() {
    let problems = upstream_problems(
        &upstream_rows(),
        &tool_rules("checkstyle", &["MethodLength"]),
        &reasons("checkstyle", "MethodLength", "formatting"),
    );
    assert_eq!(problems, ["checkstyle rule 'MethodLength' is in a catalog row and out of scope"]);
}

#[test]
fn an_out_of_scope_rule_needs_a_reason_and_a_pinned_name() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("checkstyle", &["MethodLength"]), &reasons("checkstyle", "Gone", " "));
    assert_eq!(
        problems,
        [
            "checkstyle out-of-scope rule 'Gone' is not in the pinned list",
            "checkstyle out-of-scope rule 'Gone' has no reason",
        ]
    );
}
