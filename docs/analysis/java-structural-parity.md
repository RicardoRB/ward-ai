# Java structural rules: parity with Checkstyle and PMD

> Historical note: this page describes Ward 0.12.x, the Java implementation built with Maven.
> Since 0.13.0 Ward is one native Rust binary, built and tested with Cargo (see CONTRIBUTING.md).

This report compares the thirteen `ward:java/*` rules with the Checkstyle and PMD checks they
mirror. Each tool ran on the same fixtures in `testdata/analysis/java/`, using the
repository's configuration: `config/checkstyle.xml` (strict) for Checkstyle 10.20.2 through
`maven-checkstyle-plugin` 3.6.0, and `config/pmd-ruleset.xml` for PMD 7.17.0 through
`maven-pmd-plugin` 3.28.0. Ward ran through the `DeclarativeRuleMatcher` on the same files.

Checkstyle's `MagicNumber` and PMD's rules without a Ward counterpart are not listed.

## Results per rule

| Ward rule | Checkstyle | PMD | Ward (violating) | Ward (passing) | Result |
|---|---|---|---|---|---|
| `file-length` | `FileLength`: 505 lines | none | 505 lines | none | agree |
| `method-length` | `MethodLength`: 62 lines | `NcssCount`: 61 (a different metric) | 62 lines | none | agree with Checkstyle |
| `parameter-count` | `ParameterNumber`: 6 | none | 6 | none | agree |
| `cyclomatic-complexity` | `CyclomaticComplexity`: 11 (`Dense`) | `CyclomaticComplexity`: 11 (`Dense`) | 11 (`Dense`) | none (`Branchy`, `DoWhileAtLimit` at 10) | agree |
| `cognitive-complexity` | none | `CognitiveComplexity`: 17 | 17 | none | agree |
| `star-import` | `AvoidStarImport` | none | flagged | none | agree |
| `unused-import` | `UnusedImports` | `UnnecessaryImport` | flagged | none | agree |
| `missing-javadoc` | `MissingJavadocMethod` | none | flagged | none | agree |
| `type-name` | `TypeName` | `ClassNamingConventions` | flagged | none | agree |
| `method-name` | `MethodName` | `MethodNamingConventions` | flagged | none | agree |
| `member-name` | `MemberName` | `FieldNamingConventions` | flagged | none | agree |
| `parameter-name` | `ParameterName` | `FormalParameterNamingConventions` | flagged | none | agree |
| `local-variable-name` | `LocalVariableName` | `LocalVariableNamingConventions` | flagged | none | agree |

No tool flags a passing fixture for any of these rules.

## Differences

**`method-length` counts body lines.** The rule measures the `methodBody` node, from its opening
brace to its closing brace. Checkstyle counts the same lines, and gets 62 for the fixture. PMD's
`NcssCount` counts statements, so it reports 61 for the same method.

**`cognitive-complexity` uses a simplified form.** Each `&&` and `||` adds one, and `else` adds one
without nesting. The fixture scores 17 under both Ward and PMD.

**`missing-javadoc` covers classes, interfaces, enums, records, methods and constructors.** It does
not check interface methods, and it skips methods with an `@Override` annotation. Checkstyle's
`MissingJavadocMethod` with scope `public` gives the same result on the fixtures.

**`unused-import` is textual.** A name counts as used if it appears as a token or in a comment.
A name used only as a fully qualified reference counts as unused, and a name that matches another
identifier counts as used. Neither case is in the fixtures; both are limits of the rule.

**Java 25 syntax.** The Java 25 sample uses a guarded pattern in a `switch`. Checkstyle 10.20.2
cannot parse it (`14:36: mismatched input`), so Checkstyle reports nothing for the sample, and Ward
parses it without an execution error. This is a limit of Checkstyle's parser, not of the rules.

## Fixes found by this report

- The `cyclomatic-complexity` rule counted the `while` that closes a `do … while` as a second loop,
  so a method at the limit was reported falsely. The rule now cancels the count of a `while` beside a
  `do` (`unless-sibling = "'do'"`). The fixtures `Branchy` (10) and `DoWhileAtLimit` (10) pass, and
  `Dense` (11) fails.
- The `file-length` rule counted the end-of-file line: a 505-line file was reported as 506 lines,
  so a file of exactly 500 lines would have failed. A rule that ends at the end of the file now ends
  on the last physical line. Covered by `RuleSpanTest`.

## Reproducing

Checkstyle and PMD ran through their Maven plugins on a copy of the fixture tree, with the
repository's configuration files. Ward's findings come from `DeclarativeRuleMatcher` over the same
files, using the `ClasspathRuleSource` rule set.
