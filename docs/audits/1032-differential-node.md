# Differential of the TypeScript and JavaScript rules converted by #1032 (#1031)

#1032 replaced the `text` and `*-text` keys of `forbidden-node` rule bodies with syntax-tree
shapes (see `1032-forbidden-node-text.md`). 274 TS/JS rule ids changed that way: every id whose
body at `c3bb8fd1f` (0.13.0) held a text key and whose body now holds none.

The counts below are the per-rule findings of the committed corpus reports, at `c3bb8fd1f`
("before") and now, over got 16.2.0 and Juice Shop 20.4.0. Only rules with findings in either
report are listed; every other converted rule reports 0 in both. The reports also hold more rules
now than before (903 against 686 on got, from #1088), so a rule that is new is not a converted one.

## got

| Rule | Before | Now | Why |
|---|---|---|---|
| ts/empty-catch-block | 14 | 12 | A catch block that holds only a comment is no longer empty; the tree has the comment as a child, the text regex did not see it. |
| ts/missing-frame-protection | 1 | 2 | The shape finds an `express()` app wrapped in a cast, which the text pattern missed. Both are test helper servers, labelled `un`. |
| ts/no-non-null-assertion | 191 | 345 | The text pattern matched only `[\w$.()\[\]]+!`. The shape matches every non-null assertion, including operands with spaces, calls with arguments and optional chains. All 23 labelled findings are `tp`. |
| ts/no-default-export, no-delete, no-for-in, no-namespace-import, no-process-env, no-re-export-all, no-script-url, no-skipped-tests, no-throw-literal, no-undef-init, no-unused-instantiation, tls-verification-disabled, weak-key-size | same | same | No change. |
| js/hard-coded-secret, no-default-export, no-delete, no-for-in, no-process-env | same | same | No change. |

## Juice Shop (security rules)

All converted security rules keep their count: js/insecure-random 1, js/weak-hash 1,
ts/cookie-missing-http-only 2, ts/cookie-missing-same-site 2, ts/cookie-missing-secure 2,
ts/insecure-random 1, ts/permissive-cors 2, ts/weak-hash 1.

One security rule that #1032 did not convert changed: ts/xss 3 to 2. The finding that went is a
false positive that #1031 had labelled, an object literal sent as JSON; the change of #1030/#1031
already on this branch stops it.

## Did a TS/JS security rule lose a real finding?

No. On both corpora every converted security rule reports the same count as 0.13.0 and the labels
of the findings it still reports are unchanged, every `tp` still found. The only security count that
fell is the false xss finding above. `missing-frame-protection` gained one finding.

## Rules changed by the relabelling of #1031

These are not conversions; they were changed so that each rule meets its precision minimum on the
relabelled sample (`docs/adr/0001-false-positive-policy.md`). Each has a `passing` fixture from
scratch.

| Rule | Change |
|---|---|
| empty-block, empty-catch-block | A block with a comment child is not empty (`without-child` key of `forbidden-node`). |
| no-underscore-dangle | A leading or trailing underscore on a parameter is exempt. |
| parameter-name | `_` and names with a leading underscore are accepted. |
| variable-declaration-usage-distance | Comments are not statements, and an assignment counts as the first use, as in Checkstyle. |
| hidden-field | Accessors and `#private` fields do not hide. |
| no-useless-undefined | `return undefined` is allowed when the function also returns a value (`scope-shape-for` key). |
| no-duplicate-imports | `import type X` and `import type {Y}` from one module are not merged. |
| no-confusing-void-type | A union of `void` and generics of `void` is fine. |
| no-unsafe-return | A function that declares an `any` or `unknown` return is exempt. |
| no-unsafe-argument | A callee that is `any` is skipped; a parameter typed `any`, `unknown` or a rest of them accepts any. An argument whose callee signature is unknown is reported as `low`. |
| no-unnecessary-type-assertion | `x as unknown as T` is not flagged for its inner step. |

Open: `no-floating-promises`, `no-misused-promises`, `no-unsafe-call` and `no-unsafe-member-access`
have `low` false positives on got, because the corpus has no `node_modules` and the `expect-type`
chains are untyped. They are `low`, so they carry no threshold.
