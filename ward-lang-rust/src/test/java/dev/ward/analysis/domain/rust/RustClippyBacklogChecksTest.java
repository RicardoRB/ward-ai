package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;

/** The behavior of the Clippy backlog checks that the catalog fixtures do not show. */
class RustClippyBacklogChecksTest {
  private static final String SOURCE = "m.rs";
  private static final String PUBLIC_FN = "pub fn f() {}\n";
  private static final int LOW = 3;
  private static final int SCORE = 60;
  private static final int DEFAULT_BOOLS = 3;
  private static final int TRAIT_OBJECT_LIMIT = 20;

  @Test
  void aTypeComplexityThresholdOverridesTheDefault() {
    final String source = "pub fn f(x: Vec<Vec<u8>>) {}\n";

    assertThat(RustCheckLines.lines(new RustTypeComplexityCheck("m", 0), SOURCE, source)).isEmpty();
    assertThat(
        RustCheckLines.lines(new RustTypeComplexityCheck("m", SCORE), SOURCE, source)
    ).isEmpty();
    assertThat(RustCheckLines.lines(new RustTypeComplexityCheck("m", SCORE - 1), SOURCE, source))
        .containsExactly(1);
  }

  @Test
  void aFunctionPointerAndATraitObjectWeighMoreThanAPath() {
    final String source = "pub fn f(a: fn(u8) -> u8, b: &dyn Fn(u8) -> u8, c: extern \"C\" fn(u8)) {}\n";

    assertThat(
        RustCheckLines.lines(new RustTypeComplexityCheck("m", 1), SOURCE, source)
    ).containsExactly(1, 1, 1);
    assertThat(
        RustCheckLines.lines(new RustTypeComplexityCheck("m", TRAIT_OBJECT_LIMIT), SOURCE, source)
    ).containsExactly(1, 1);
  }

  @Test
  void aCognitiveComplexityThresholdAndTheReturnTypeDecideWhatIsReported() {
    final String ifs = "pub fn f(x: u32) { if x > 1 {} if x > 2 {} if x > 3 {} }\n";
    final String exits = "pub fn g(x: Option<u8>) -> Option<u8> { x?; x?; x?; x?; x?; x?; Some(1) }\n";
    final String alias = "pub fn h(x: Option<u8>) -> Res { x?; x?; x?; x?; x?; x?; Ok(1) }\n";

    assertThat(
        RustCheckLines.lines(new RustCognitiveComplexityCheck("m", LOW), SOURCE, ifs)
    ).containsExactly(1);
    assertThat(
        RustCheckLines.lines(new RustCognitiveComplexityCheck("m", LOW + 1), SOURCE, ifs)
    ).isEmpty();
    assertThat(
        RustCheckLines.lines(new RustCognitiveComplexityCheck("m", LOW), SOURCE, exits)
    ).containsExactly(1);
    assertThat(
        RustCheckLines.lines(new RustCognitiveComplexityCheck("m", LOW), SOURCE, alias)
    ).isEmpty();
  }

  @Test
  void theBoolLimitOfTheNameLintsIsAnOption() {
    final String source = "pub struct S { a: bool, b: bool, c: u8 }\n"
        + "pub fn f(a: bool, b: bool, c: u8) {}\n";

    assertThat(
        RustCheckLines.lines(
            new RustNameCheck("m", "struct-excessive-bools", DEFAULT_BOOLS),
            SOURCE,
            source
        )
    )
        .isEmpty();
    assertThat(
        RustCheckLines.lines(new RustNameCheck("m", "struct-excessive-bools", 1), SOURCE, source)
    )
        .containsExactly(1);
    assertThat(
        RustCheckLines.lines(new RustNameCheck("m", "fn-params-excessive-bools", 1), SOURCE, source)
    )
        .containsExactly(2);
  }

  @Test
  void theModuleFileLintNeedsTheFileName() {
    final RustItemCheck check = new RustItemCheck("m", "mod-module-files");

    assertThat(RustCheckLines.lines(check, "mod.rs", PUBLIC_FN)).containsExactly(1);
    assertThat(RustCheckLines.lines(check, "src/a/mod.rs", PUBLIC_FN)).containsExactly(1);
    assertThat(RustCheckLines.lines(check, "src/a/amod.rs", PUBLIC_FN)).isEmpty();
    assertThat(RustCheckLines.lines(check, "crates/x/tests/common/mod.rs", PUBLIC_FN)).isEmpty();
    assertThat(RustCheckLines.lines(check, "tests/mod.rs", PUBLIC_FN)).isEmpty();
    assertThat(RustCheckLines.lines(check, "crates/x/src/tests/mod.rs", PUBLIC_FN)).containsExactly(
        1
    );
    assertThat(check.matches(RustScopeFixtures.tree(PUBLIC_FN))).isEmpty();
  }

  @Test
  void anAssertionWithNamedOrNonExpressionArgumentsIsLeftAlone() {
    final RustAssertCheck check = new RustAssertCheck("m");

    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: bool) { assert!(x); }\n")
    ).containsExactly(1);
    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: bool) { assert!(x, \"m\"); }\n")
    ).isEmpty();
    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: u8) { assert_eq!(x, 1, \"m\"); }\n")
    ).isEmpty();
    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: u8) { std::assert_eq!(x, 1); }\n")
    ).containsExactly(1);
  }

  @Test
  void aBitwiseOperandIsReportedOnEitherSideAndOnlyWhenDecimal() {
    final RustBitwiseOperandCheck check = new RustBitwiseOperandCheck("m");

    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: u32) { x & 10; 10u32 | x; x ^= 12; }\n")
    ).hasSize(LOW);
    assertThat(
        RustCheckLines.lines(check, SOURCE, "fn f(x: u32) { x & 0x10; x & 8; x & 7; x + 10; }\n")
    ).isEmpty();
  }
}
