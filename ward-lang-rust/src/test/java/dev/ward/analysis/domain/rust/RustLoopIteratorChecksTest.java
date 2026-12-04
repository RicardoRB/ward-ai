package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The while-let, index and find loop checks, on one-line sources. */
class RustLoopIteratorChecksTest {
  private static final String MESSAGE = "m";

  private static List<RuleMatch> run(final RustSyntaxCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  private static List<RuleMatch> run(final RustTypedCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  @Test
  void aWhileLetOverNextOfAnIteratorThatTheBodyDoesNotUseIsReported() {
    final RustWhileLetIteratorCheck check = new RustWhileLetIteratorCheck(MESSAGE);

    assertThat(
        run(
            check,
            "fn f(v: &[i32]) { let mut it = v.iter(); while let Some(x) = it.next() { g(x); } }"
        )
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(v: &[i32]) { let mut it = v.iter(); while let Some(x) = it.next() { it.next(); g(x); } }"
        )
    )
        .isEmpty();
  }

  @Test
  void aLoopThatStartsByMatchingNextAndBreakingIsReported() {
    final RustWhileLetLoopCheck check = new RustWhileLetLoopCheck(MESSAGE);

    assertThat(
        run(
            check,
            "fn f(mut it: I) { loop { let x = match it.next() { Some(x) => x, None => break }; g(x); } }"
        )
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(mut it: I) { loop { h(); let x = match it.next() { Some(x) => x, None => break }; g(x); } }"
        )
    )
        .isEmpty();
  }

  @Test
  void aPopThatFollowsAnIsEmptyTestOfTheSameVectorIsReported() {
    final RustManualWhileLetSomeCheck check = new RustManualWhileLetSomeCheck(MESSAGE);

    assertThat(
        run(
            check,
            "fn f(mut v: Vec<i32>) { while !v.is_empty() { let x = v.pop().unwrap(); g(x); } }"
        )
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(mut v: Vec<i32>) { while !v.is_empty() { h(); let x = v.pop().unwrap(); g(x); } }"
        )
    )
        .isEmpty();
  }

  @Test
  void aLetThatTheNextIfAssignsInEveryBranchIsReported() {
    final RustLateInitCheck check = new RustLateInitCheck(MESSAGE);

    assertThat(run(check, "fn f(c: bool) -> i32 { let x; if c { x = 1; } else { x = 2; } x }"))
        .hasSize(1);
    assertThat(run(check, "fn f(c: bool) -> i32 { let mut x = 0; if c { x = 1; } x }")).isEmpty();
  }

  @Test
  void aLoopWithOneNameIndexedByTheCounterIsReportedButTwoNamesAreNot() {
    final RustRangeLoopCheck check = new RustRangeLoopCheck(MESSAGE);

    assertThat(run(check, "fn f(v: &[i32]) { for i in 0..v.len() { g(v[i]); } }")).hasSize(1);
    assertThat(run(check, "fn f(v: &[i32], w: &[i32]) { for i in 0..v.len() { g(v[i], w[i]); } }"))
        .isEmpty();
    assertThat(
        run(
            check,
            "fn f(v: &[i32], w: &[i32]) { for i in 0..v.len() { g(v[i]); assert!(w[i] > 0); } }"
        )
    )
        .isEmpty();
    assertThat(run(check, "fn f(v: &[i32]) { for i in 1..v.len() { g(v[i - 1]); } }")).isEmpty();
  }

  @Test
  void aLoopOverTheKeysOrValuesOfATypedMapIsReported() {
    final RustForKvMapCheck check = new RustForKvMapCheck(MESSAGE);

    assertThat(run(check, "fn f(m: &HashMap<i32, i32>) { for (_, v) in m { g(v); } }")).hasSize(1);
    assertThat(run(check, "fn f(m: HashMap<i32, i32>) { for (k, _) in &m { g(k); } }")).hasSize(1);
    assertThat(
        run(check, "fn f(m: &HashMap<i32, i32>) { for (k, v) in m { g(k, v); } }")
    ).isEmpty();
    assertThat(run(check, "fn f(m: &[(i32, i32)]) { for (_, v) in m { g(v); } }")).isEmpty();
  }

  @Test
  void aLoopThatReturnsTheFirstMatchBeforeANoneTailIsReported() {
    final RustFindLoopCheck check = new RustFindLoopCheck(MESSAGE);

    assertThat(
        run(
            check,
            "fn f(v: &[i32]) -> Option<&i32> { for x in v { if *x > 3 { return Some(x); } } None }"
        )
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(v: &[i32]) -> Option<i32> { for x in v { if *x > 3 { return Some(*x + 1); } } None }"
        )
    )
        .isEmpty();
  }

  @Test
  void aLoopThatOnlyUsesTheSomeItemsOfAnIteratorIsReported() {
    final RustManualFlattenCheck check = new RustManualFlattenCheck(MESSAGE);

    assertThat(
        run(check, "fn f(v: &[Option<i32>]) { for x in v { if let Some(y) = x { g(y); } } }")
    )
        .hasSize(1);
    assertThat(
        run(
            check,
            "fn f(v: &[Option<i32>]) { for x in v { if let Some(y) = x { g(y); } else { h(); } } }"
        )
    )
        .isEmpty();
  }
}
