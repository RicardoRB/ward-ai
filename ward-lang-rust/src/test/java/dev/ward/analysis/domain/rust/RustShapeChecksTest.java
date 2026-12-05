package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The statement and expression checks of Clippy's manual-* lints, on one-line sources. */
class RustShapeChecksTest {
  private static final String MESSAGE = "m";

  private static List<RuleMatch> run(final RustSyntaxCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  private static List<RuleMatch> run(final RustTypedCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  @Test
  void aLetThatIsReturnedAtOnceIsReportedUnlessItHasATypeOrAnAttribute() {
    final RustLetAndReturnCheck check = new RustLetAndReturnCheck(MESSAGE);

    assertThat(run(check, "fn f() -> i32 { let x = g(); x }")).hasSize(1);
    assertThat(run(check, "fn f() -> i32 { let x: i32 = g(); x }")).isEmpty();
    assertThat(run(check, "fn f() -> i32 { #[expect(unused)] let x = g(); x }")).isEmpty();
    assertThat(run(check, "fn f() -> i32 { let x = g(); x + 1 }")).isEmpty();
    assertThat(run(check, "fn f() -> i32 { let x = g().h(); x }")).isEmpty();
  }

  @Test
  void maxThenMinWithOrderedLiteralBoundsIsReported() {
    final RustClampCheck check = new RustClampCheck(MESSAGE);

    assertThat(run(check, "fn f(x: i32) -> i32 { x.max(1).min(10) }")).hasSize(1);
    assertThat(run(check, "fn f(x: i32) -> i32 { x.min(10).max(1) }")).hasSize(1);
    assertThat(run(check, "fn f(x: i32) -> i32 { x.max(10).min(1) }")).isEmpty();
    assertThat(run(check, "fn f(x: i32) -> i32 { x.max(1).max(10) }")).isEmpty();
    assertThat(run(check, "fn f(x: i32, a: i32) -> i32 { x.max(a).min(10) }")).isEmpty();
  }

  @Test
  void anOrPatternOfConsecutiveIntegersIsReportedButAGapIsNot() {
    final RustRangePatternsCheck check = new RustRangePatternsCheck(MESSAGE);

    assertThat(run(check, "fn f(n: i32) -> bool { match n { 1 | 2 | 3 => true, _ => false } }"))
        .hasSize(1);
    assertThat(run(check, "fn f(n: i32) -> bool { matches!(n, 4 | 5 | 6) }")).hasSize(1);
    assertThat(run(check, "fn f(n: i32) -> bool { match n { 1 | 2 | 4 => true, _ => false } }"))
        .isEmpty();
    assertThat(run(check, "fn f(n: i32) -> bool { matches!(n, 1 | 2) }")).isEmpty();
  }

  @Test
  void aStartsWithFollowedByASliceOfTheSameLengthIsReported() {
    final RustStripCheck check = new RustStripCheck(MESSAGE);

    assertThat(
        run(check, "fn f(s: &str) -> &str { if s.starts_with(\"ab\") { &s[2..] } else { s } }")
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(s: &str) -> &str { if s.ends_with(\"xy\") { &s[..s.len() - 2] } else { s } }"
        )
    )
        .hasSize(1);
    assertThat(
        run(check, "fn f(s: &str) -> &str { if s.starts_with(\"ab\") { &s[3..] } else { s } }")
    )
        .isEmpty();
    assertThat(run(check, "fn f(s: &str) -> &str { if s.starts_with('a') { &s[1..] } else { s } }"))
        .hasSize(1);
  }

  @Test
  void aSwapThroughATemporaryThatIsNotReadLaterIsReported() {
    final RustManualSwapCheck check = new RustManualSwapCheck(MESSAGE);

    assertThat(run(check, "fn f(mut x: i32, mut y: i32) { let t = x; x = y; y = t; }")).hasSize(1);
    assertThat(run(check, "fn f(mut x: i32, mut y: i32) { let t = x; x = y; y = t; g(t); }"))
        .isEmpty();
    assertThat(run(check, "fn f(mut x: i32, mut y: i32) { let t = x; x = y; y = t + 1; }"))
        .isEmpty();
    assertThat(run(check, "fn f(mut v: Vec<i32>) { let t = v[0]; v[0] = v[1]; v[1] = t; }"))
        .isEmpty();
  }

  @Test
  void unwrappingAGetOfATypedSequenceIsReportedButOfAMapOrUnknownTypeIsNot() {
    final RustGetUnwrapCheck check = new RustGetUnwrapCheck(MESSAGE);

    assertThat(run(check, "fn f(v: &[i32]) -> i32 { *v.get(1).unwrap() }")).hasSize(1);
    assertThat(run(check, "fn f(mut v: Vec<i32>) { *v.get_mut(1).unwrap() += 1; }")).hasSize(1);
    assertThat(run(check, "fn f(m: &HashMap<i32, i32>) -> i32 { *m.get(&1).unwrap() }")).isEmpty();
    assertThat(run(check, "fn f() -> i32 { *v.get(1).unwrap() }")).isEmpty();
  }

  @Test
  void aHasherThatIsBuiltFedOnceAndFinishedIsReported() {
    final RustManualHashOneCheck check = new RustManualHashOneCheck(MESSAGE);

    assertThat(
        run(
            check,
            "fn f(s: &S, v: i32) -> u64 { let mut h = s.build_hasher(); v.hash(&mut h); h.finish() }"
        )
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(s: &S, v: i32, w: i32) -> u64 { let mut h = s.build_hasher(); v.hash(&mut h); w.hash(&mut h); h.finish() }"
        )
    )
        .isEmpty();
  }
}
