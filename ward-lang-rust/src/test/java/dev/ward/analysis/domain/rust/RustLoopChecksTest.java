package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The loop checks of Clippy's manual and needless loop lints, on one-line sources. */
class RustLoopChecksTest {
  private static final String MESSAGE = "m";

  private static List<RuleMatch> run(final RustSyntaxCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  private static List<RuleMatch> run(final RustTypedCheck check, final String source) {
    return check.matches(RustScopeFixtures.tree(source));
  }

  @Test
  void aCounterThatStepsOnceAndIsNotReadAfterTheLoopIsReported() {
    final RustCounterLoopCheck check = new RustCounterLoopCheck(MESSAGE);

    assertThat(run(check, "fn f(v: &[i32]) { let mut i = 0; for x in v { g(x, i); i += 1; } }"))
        .hasSize(1);
    assertThat(
        run(check, "fn f(v: &[i32]) { let mut i = 0; for x in v { g(x, i); i += 1; } h(i); }")
    )
        .isEmpty();
    assertThat(run(check, "fn f(v: &[i32]) { let mut i = 0; for x in v { g(x, i); i += 2; } }"))
        .isEmpty();
    assertThat(
        run(
            check,
            "fn f(v: &[i32]) { let mut i = 0; for x in v { if x > 1 { continue; } i += 1; } }"
        )
    )
        .isEmpty();
  }

  @Test
  void aCounterThatTheStatementsBetweenTheLetAndTheLoopReadIsLeftAlone() {
    final RustCounterLoopCheck check = new RustCounterLoopCheck(MESSAGE);

    assertThat(
        run(check, "fn f(v: &[i32]) { let mut i = 0; let n = 3; for x in v { g(x, i); i += 1; } }")
    )
        .hasSize(1);
    assertThat(
        run(check, "fn f(v: &[i32]) { let mut i = 0; h(i); for x in v { g(x, i); i += 1; } }")
    )
        .isEmpty();
  }

  @Test
  void aSingleElementArrayLoopIsReportedButATwoElementOneIsNot() {
    final RustSingleElementLoopCheck check = new RustSingleElementLoopCheck(MESSAGE);

    assertThat(run(check, "fn f() { for x in [1] { g(x); } }")).hasSize(1);
    assertThat(run(check, "fn f(v: i32) { for x in &[v] { g(x); } }")).hasSize(1);
    assertThat(run(check, "fn f() { for x in [1, 2] { g(x); } }")).isEmpty();
  }

  @Test
  void aLoopThatPushesTheSameValueIsReportedButOneThatPushesTheCounterIsNot() {
    final RustSameItemPushCheck check = new RustSameItemPushCheck(MESSAGE);

    assertThat(run(check, "fn f() { let mut v = Vec::new(); for _ in 0..5 { v.push(2); } }"))
        .hasSize(1);
    assertThat(run(check, "fn f() { let mut v = Vec::new(); for i in 0..5 { v.push(i); } }"))
        .isEmpty();
  }
}
