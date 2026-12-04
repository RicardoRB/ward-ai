package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.List;
import org.junit.jupiter.api.Test;

class RustRustcLintChecksTest {
  private static final int SECOND = 2;
  private static final int THIRD = 3;

  private static List<Integer> lines(final RuleCheck check, final String source) {
    final List<RuleMatch> found = check.matches(RustScopeFixtures.tree(source));
    return found.stream().map(match -> match.span().startLine()).toList();
  }

  @Test
  void anUnusedLabelIsReportedButAUsedOrShadowedOneIsNot() {
    final RuleCheck check = new RustUnusedLabelsCheck("m");

    assertThat(lines(check, "fn f() {\n 'a: loop { break; }\n}\n")).containsExactly(SECOND);
    assertThat(lines(check, "fn f() {\n 'a: loop { break 'a; }\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n 'a: loop { continue 'a; }\n}\n")).isEmpty();
  }

  @Test
  void anUnusedLifetimeIsReportedButAUsedOneIsNot() {
    final RuleCheck check = new RustUnusedLifetimesCheck("m");

    assertThat(lines(check, "fn f<'a>(x: u8) {}\n")).containsExactly(1);
    assertThat(lines(check, "fn f<'a>(x: &'a u8) {}\n")).isEmpty();
    assertThat(lines(check, "type A<'a> = u8;\n")).isEmpty();
  }

  @Test
  void aLifetimeNamedOnceIsSingleUseButTwoMentionsAreNot() {
    final RuleCheck check = new RustSingleUseLifetimesCheck("m");

    assertThat(lines(check, "fn f<'a>(x: &'a u8) {}\n")).containsExactly(1);
    assertThat(lines(check, "fn f<'a>(x: &'a u8) -> &'a u8 { x }\n")).isEmpty();
  }

  @Test
  void aStaticBoundedLifetimeIsRedundant() {
    final RuleCheck check = new RustRedundantLifetimesCheck("m");

    assertThat(lines(check, "fn f<'a: 'static>(x: &'a u8) {}\n")).hasSize(1);
    assertThat(lines(check, "fn f<'a, 'b: 'a>(x: &'a u8, y: &'b u8) {}\n")).isEmpty();
  }

  @Test
  void anIrrefutableLetPatternIsReportedButARefutableOneIsNot() {
    final RuleCheck check = new RustIrrefutableLetCheck("m");

    assertThat(lines(check, "fn f(v: i32) {\n if let x = v {}\n}\n")).containsExactly(SECOND);
    assertThat(lines(check, "fn f(v: Option<i32>) {\n if let Some(x) = v {}\n}\n")).isEmpty();
    assertThat(lines(check, "const K: i32 = 1;\nfn f(v: i32) {\n if let K = v {}\n}\n"))
        .isEmpty();
    assertThat(lines(check, "fn f(v: i32) {\n if let x @ 1 = v {}\n}\n")).isEmpty();
  }

  @Test
  void typeAliasBoundsAreReportedButAssociatedTypesAreNot() {
    final RuleCheck check = new RustTypeAliasBoundsCheck("m");

    assertThat(lines(check, "type A<T: Clone> = Vec<T>;\n")).containsExactly(1);
    assertThat(lines(check, "type A<T> = Vec<T>;\n")).isEmpty();
    assertThat(lines(check, "trait H {\n type I: Clone;\n}\n")).isEmpty();
  }

  @Test
  void aRepeatedAttributeOfTheFixedSetIsReported() {
    final RuleCheck unused = RustDuplicateAttributesCheck.builtins("m");
    final RuleCheck macros = RustDuplicateAttributesCheck.macros("m");

    assertThat(lines(unused, "#[inline]\n#[inline]\nfn f() {}\n")).containsExactly(SECOND);
    assertThat(lines(unused, "#[inline]\n#[must_use]\nfn f() -> u8 { 1 }\n")).isEmpty();
    assertThat(lines(macros, "#[test]\n#[test]\nfn f() {}\n")).containsExactly(SECOND);
    assertThat(lines(macros, "#[test]\n#[ignore]\nfn f() {}\n")).isEmpty();
  }

  @Test
  void aNoMangleConstIsReportedButAStaticIsNot() {
    final RuleCheck check = new RustNoMangleConstCheck("m");

    assertThat(lines(check, "#[no_mangle]\npub const X: i32 = 1;\n")).hasSize(1);
    assertThat(lines(check, "#[no_mangle]\npub static X: i32 = 1;\n")).isEmpty();
    assertThat(lines(check, "pub const X: i32 = 1;\n")).isEmpty();
  }

  @Test
  void anInferableOutlivesBoundIsReportedButAStaticBoundIsNot() {
    final RuleCheck check = new RustExplicitOutlivesCheck("m");

    assertThat(lines(check, "struct W<'a, T: 'a>(&'a T);\n")).hasSize(1);
    assertThat(lines(check, "struct W<T: 'static>(&'static T);\n")).isEmpty();
  }
}
