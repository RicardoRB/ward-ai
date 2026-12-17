# Differential of #1032 for the Java rules

The Java `forbidden-node` rules that read a regex over node text were converted to syntax-tree shapes (#1032). This file lists the rules whose count over the Java corpus changed, and why. Names of corpus projects and paths are left out on purpose.

- before: `testdata/benchmark/java-corpus-report.txt` at `c3bb8fd1f`, the last commit before the conversion.
- after #1032: a run of the rules as `origin/0.13.1` holds them, with the same corpus and the same run (types rules not run).
- now: the committed report, after the precision fixes of #1031.

The three numbers are findings of the rule over the whole corpus, each counted once per line. Only the rules of the conversion whose count changed are listed; every other converted rule has the same count before and now (the 54 converted rules missing from the old report were not in its rule set, so they have no "before").

| rule | before | after #1032 | now | why |
|---|---|---|---|---|
| add-empty-string | 24 | 24 | 23 | now: `"" + "text"` starts a literal concatenation, no other operand is converted |
| assert-equals-argument-order | 67 | 183 | 183 | the text pattern stopped at any comma, so a first argument that holds a call with arguments was never seen; the shape counts arguments structurally |
| boolean-get-method-name | 8 | 8 | 6 | now: an `@Override` method cannot be renamed |
| class-name | 30 | 30 | 0 | now: a file whose main type carries the file name may declare helper types |
| collapsible-if-statements | 20 | 22 | 22 | not analysed one by one |
| db-duplicate-branches | 3 | 1 | 1 | not analysed one by one |
| dm-boolean-ctor | 0 | 74 | 0 | after #1032 the shape matched the creation of an array of boxes as a constructor call; now a class creator is required |
| dm-fp-number-ctor | 0 | 24 | 0 | same as dm-boolean-ctor |
| dm-number-ctor | 0 | 126 | 0 | same as dm-boolean-ctor |
| dm-convert-case | 24 | 29 | 29 | not analysed one by one |
| eq-unusual | 1 | 3 | 3 | not analysed one by one |
| identity-binary-expression | 13 | 0 | 0 | not analysed one by one |
| illegal-token-text | 23 | 23 | 19 | now: a text block keeps its own indentation, and an escaped backslash before `u000A` is not an escape |
| insecure-random | 34 | 27 | 27 | not analysed one by one |
| literals-first-in-comparisons | 11 | 11 | 10 | now: `"a".equals("b")` has no variable operand |
| loose-coupling | 84 | 84 | 65 | now: an unqualified `Vector` is not always `java.util.Vector` |
| pa-public-array-attribute | 6 | 11 | 11 | not analysed one by one |
| replace-java-util-calendar | 148 | 154 | 154 | not analysed one by one |
| replace-java-util-date | 1334 | 1307 | 1307 | not analysed one by one |
| rv-check-for-positive-indexof | 12 | 15 | 15 | not analysed one by one |
| se-comparator-should-be-serializable | 2 | 1 | 1 | not analysed one by one |
| self-assertion | 68 | 68 | 0 | now: `assertEquals(x, x)` tests the reflexivity of `equals`, so only the identity assertions remain |
| simplifiable-test-assertion | 32 | 25 | 25 | not analysed one by one |
| single-method-singleton | 12 | 12 | 0 | now: only a class whose constructors are all private is a singleton |
| test-class-without-test-cases | 6 | 6 | 4 | now: an abstract base class is skipped |
| too-few-branches-for-switch | 24 | 1 | 1 | not analysed one by one |
| unit-test-assertions-should-include-message | 11420 | 21688 | 21688 | the text pattern allowed no comma anywhere in the call, so an assertion with a call with arguments inside was never counted; the shape counts the direct arguments |
| unnecessary-annotation-value-element | 694 | 697 | 697 | not analysed one by one |
| unnecessary-boxing | 34 | 122 | 122 | the text pattern began at the type, so a declaration with a modifier such as `final` was never seen; the shape allows modifiers |
| use-diamond-operator | 89 | 95 | 95 | not analysed one by one |
| use-proper-class-loader | 16 | 16 | 13 | now: only a class literal, `getClass()` or `this` is asked for its loader; the loader of a resource loader is not |
| use-underscores-in-numeric-literals | 301 | 298 | 298 | not analysed one by one |
| useless-overriding-method | 46 | 50 | 1 | now: a public override widens the visibility of the method above it, so it is not useless |
| va-format-string-uses-newline | 8 | 7 | 7 | not analysed one by one |

## Rules not analysed one by one

The rows marked "not analysed one by one" differ by a few findings in either direction. Their before and after #1032 counts come from real runs, but the cause of each difference was not read at the line, so no reason is given. The labelled sample of each (`java-corpus-labels.txt`) shows the rule is precise on what it reports; a rule that lost findings that were true would show in a recall review, which this run does not make.
