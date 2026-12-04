package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The syntax-only checks of the Clippy correctness lints and of undocumented unsafe code. */
class RustSyntaxChecksTest {
  private static final int IMPL_LINE = 11;
  private static final int THIRD_FUNCTION = 3;
  private static final int SECOND_PAIR = 6;
  private static final int LAST_ARRAY = 8;

  private static List<Integer> lines(final RuleCheck check, final String source) {
    final List<RuleMatch> found =
        check.matches(RustScopeFixtures.tree(source), null, RustScopeFixtures.unit(source));
    return found.stream().map(match -> match.span().startLine()).toList();
  }

  @Test
  void anUnsafeBlockNeedsASafetyCommentOnItsLineOrAboveItsStatement() {
    final RustUndocumentedUnsafeCheck check = new RustUndocumentedUnsafeCheck("m");
    final String source = "fn a() {\n  unsafe { f() };\n}\n"
        + "fn b() {\n  // SAFETY: ok\n  let x = g(\n    unsafe { f() },\n  );\n}\n"
        + "fn c() { unsafe { f() } /* safety: ok */ }\n"
        + "unsafe impl Send for T {}\n"
        + "/* x\n * SAFETY: ok\n */\n#[a]\nunsafe impl Sync for T {}\n";

    assertThat(lines(check, source)).containsExactly(2, IMPL_LINE);
  }

  @Test
  void aTreeWithoutItsFileHasNoUndocumentedUnsafe() {
    final RustUndocumentedUnsafeCheck check = new RustUndocumentedUnsafeCheck("m");

    assertThat(check.matches(RustScopeFixtures.tree("fn a() { unsafe { f() }; }"))).isEmpty();
  }

  @Test
  void aLoopThatLeavesOnEveryPathNeverLoops() {
    final RustNeverLoopCheck check = new RustNeverLoopCheck("m");
    final String source = "fn a() { loop { break; } }\n"
        + "fn b(n: i32) { 'o: while n > 0 { match n { 1 => return, _ => break 'o } } }\n"
        + "fn c(n: i32) { for x in y { if n > 0 { break } else { return } } }\n"
        + "fn d(n: i32) { loop { if n > 0 { break } } }\n"
        + "fn e(n: i32) { loop { match n { 1 => return, _ => {} } } }\n"
        + "fn f(n: i32) { loop { if n > 0 { continue } return } }\n"
        + "fn g() { loop { panic!() } }\n"
        + "fn h() { loop { match 1 {} } }\n";

    assertThat(lines(check, source)).containsExactly(1, 2, THIRD_FUNCTION);
  }

  @Test
  void aRepeatedConditionOfAnElseIfChainIsReportedUnlessItHasEffects() {
    final RustIfsSameCondCheck check = new RustIfsSameCondCheck("m");
    final String source = "fn a() { if x { } else if y { } else if x { } }\n"
        + "fn b() { if f() { } else if f() { } }\n"
        + "fn c() { if let A = x { } else if let A = x { } }\n"
        + "fn d() { if x { } if x { } }\n"
        + "fn e() { if x { if x { } } else if z { } }\n";

    assertThat(lines(check, source)).containsExactly(1);
  }

  @Test
  void twoAssignmentsThatCopyEachOtherBackAndForthAreReported() {
    final RustAlmostSwappedCheck check = new RustAlmostSwappedCheck("m");
    final String source = "fn a() {\n  x = y;\n  y = x;\n}\n"
        + "fn b() {\n  s.a = s.b;\n  s.b = s.a\n}\n"
        + "fn c() {\n  x = y;\n  y = x + 1;\n}\n"
        + "fn d() {\n  x = y;\n  let z = 1;\n  y = x;\n}\n"
        + "fn e() {\n  x = x;\n  x = x;\n}\n"
        + "fn f() {\n  v[0] = v[1];\n  v[1] = v[0];\n}\n";

    assertThat(lines(check, source)).containsExactly(2, SECOND_PAIR);
  }

  @Test
  void anArrayElementThatStartsALineWithAGluedOperatorLacksAComma() {
    final RustMissingCommaCheck check = new RustMissingCommaCheck("m");
    final String source = "fn a() { [1, 2\n -3, 4]; }\n"
        + "fn b() { [1, 2\n - 3, 4]; }\n"
        + "fn c() { [1, 2 -3]; }\n"
        + "fn d() { [1 +\n 3]; }\n"
        + "fn e() { [1, 2\n *3]; }\n";

    assertThat(lines(check, source)).containsExactly(1, LAST_ARRAY);
  }
}
