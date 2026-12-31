# ADR 0001: How Ward keeps false positives down

- Status: accepted
- Date: 2026-11-23
- Changed: 2026-12-23, a rule may apply to production code only (#1375)
- Changed: 2026-12-24, a style rule may leave a preset because of its volume (#1392)
- Issues: #724, #726, #759, #760, #762, #1375, #1392

## Context

Users of the `strict` preset keep reporting false positives, mostly in Java's taint rules (#704, #712, #759). The corpus tests did not catch them, for three reasons.

The first reason is coverage. The pinned corpora contain no code where those rules fire. In the Java corpus, `server-side-request-forgery` and `log-forging` report 0 findings, and about 500 of the 1,057 Java rules report nothing. A rule that never fires has no false-positive rate that anyone can measure.

The second reason is the size of the sample. The corpus tests label a sample of findings: the first 3 to 5 findings of each rule, in path order. In Java that is 755 labels for about 90,000 findings. Labelling more findings does not scale with the number of rules and projects.

The third reason is how a rule gets fixed. Each fix covered only the shape that was reported. #704 taught `server-side-request-forgery` to recognise an allow-list guard inside the method that holds the sink. The same guard in a called method, which is the usual shape in a layered project, is still reported (#759).

Other tools deal with this in other ways:

- **PMD** (`pmdtester`) and **Checkstyle** (`checkstyle-tester`) run the base version and the changed version of the tool over a list of large real projects on every pull request. A reviewer then reads only the findings that the change adds or removes. Nobody labels the full output.
- **SpotBugs** gives every finding a confidence. A detector lowers the confidence when it cannot prove the case, and by default the tool reports only medium confidence and above. The tool prefers to miss a bug rather than report a false one.
- **All three tools** turn each reported false positive into a permanent regression test.

## Decision

Ward keeps false positives down with four mechanisms, one for each way a false positive gets in.

1. **Every reported false positive becomes a permanent test.** The fix adds the reported shape to the `passing` fixture of the rule, and the `violating` fixture must still report. When a fix covers only one shape, it also checks the near variants: the same guard in a called method, in a helper, or behind a local.

2. **Corpus tests run `strict` and fail on an unlisted false positive.** Every language runs the `strict` preset plus every security rule over its pinned corpora. A finding labelled `fp` fails the test unless `benchmark/<corpus>-approximations.txt` lists it together with an open issue. These lists should only get shorter (#724).
   - A finding of low certainty is labelled too, and at least 90 % of the labelled ones of each rule must be right (#1414, decided by the owner on 2026-12-30). Below that the test fails. The minimum is the same for a small sample and for a rule in no preset, and there is no exception list. A rule below it is fixed, reports nothing where it is not certain, or goes to the owner for a decision on its preset.

3. **A differential corpus** (#760):
   - Each language has many pinned real projects, and at least one of them is a layered web application or service whose request input reaches URLs, logs, files, queries, redirects and templates.
   - Every change to a rule produces a report of the findings it adds and removes over those projects, and the change is not merged until each added finding has been reviewed.
   - The `corpus-changed` job of `.github/workflows/rust.yml` checks this on every pull request into a work branch: `testdata/corpus/affected.sh` maps the changed files to the corpora and rule ids they can affect (a change to a check, a taint spec, the engine, a frontend or the api means every rule of the languages it reaches), and each corpus test runs only those rules with `WARD_CORPUS_CHANGED` and fails on any difference from its committed rows. Pull requests into `main` run every corpus.
   - Full labelling is kept for security rules only. Those rules are few and report few findings.

4. **Confidence for taint findings** (#762):
   - A taint flow that crosses something the engine assumed rather than proved gets the confidence `possible`; a fully resolved flow is `proven`. Examples: a call into project code that the engine does not follow, a guard it cannot evaluate, a type it cannot resolve, or a non-final collection read as an allow-list.
   - By default, presets report only `proven` findings, and the rule option `min-confidence = "possible"` shows the `possible` ones as well.
   - The differential report of mechanism 3 measures the change. No labelled true positive may be lost without a listed reason and an issue to make the engine follow that path.

The rule set is never made quieter by any of these means:

- suppressions, exclusions, or turning a rule off in a preset, except for the narrow exceptions below;
- weakening a security rule to make a corpus pass, such as treating a non-sanitizer as a sanitizer or exempting a whole class of sinks;
- options named after a tool. A behaviour that differs between tools becomes a separate Ward rule.

### Exception: a rule for production code only

Some defects matter in the code that users run and not in a test. A rule may then say that it applies to production code only, with `test-code = "skip"` in its body. This is decided rule by rule:

- The rule is listed in `testdata/catalog/test-code-skip.txt` with the reason why its defect does not matter in a test. Low precision alone is not a reason.
- A rule of the category `security` never does this.
- The differential report of the change names the true positives in test code that are lost.
- The minimum precision of a preset does not change, and a rule that then reports nothing on the corpora stays out of the presets: no findings prove no precision.

It is not a general exclusion of tests: every other rule keeps reporting them. `catalog_contract.rs` checks the list and the category. The older `sources = "main"` parameter, which some rules already use, is not changed by this decision.

### Exception: a style rule that most projects do not ask for

A correct finding can still be noise. On large projects a few style rules gave most of the findings of both presets, so the first report was too long to act on. A rule may then move from `standard` to `strict`, or from `strict` to no preset. This is decided rule by rule, by the owner:

- Its findings are right. A rule that reports correct code is fixed first, with mechanism 1; it is never moved to hide a false positive.
- It states a taste, such as a line length, an order or a name. A rule that finds a defect stays, however many findings it has, and so does every rule of the category `security`.
- The decision rests on the findings counted on large real projects and on the documented defaults of common tools, which are read as a reference and not copied.
- The rule stays in the catalog and runs when `ward-rules.toml` names it. A rule in no preset is listed in `testdata/presets/opt-in/<language>.txt` with the reason.

## Consequences

- Rules that never fire in the corpus get measured once the differential corpus adds projects in which they fire.
- The cost of review grows with the size of a change, not with the size of the corpus, so the project list can grow to dozens of projects per language.
- Every pull request that changes a rule states its differential report. The orchestrator of a release reviews that report before merging.
- Mechanism 4 can hide a true positive whose flow the engine does not yet follow. That is a deliberate trade, and the issue opened for each lost true positive records it.
- The corpus projects are only measured. None of their code, text or tests goes into a rule, fixture or document, as AGENTS.md requires.

## Alternatives considered

- **Label more findings per rule.** This does not scale (90,000 findings in Java), and it still says nothing about rules that never fire.
- **Rely on parity with the original tools (#725).** This helps to find cases where Ward reports and the original tool does not. It cannot tell whether either of them is right, and some Ward rules have no counterpart, so it supports the other mechanisms and does not replace them.
- **Fix only the reported shape.** This is what happened before, and it is why #759 followed #704.
