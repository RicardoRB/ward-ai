package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The behavior of the Clippy backlog checks that the catalog fixtures do not show. */
class RustClippyBacklogChecksTest {
  private static final String PUBLIC_UNSAFE = "pub unsafe fn f() {}\n";
  private static final String PUBLIC_RESULT = "pub fn f() -> Result<(), ()> { Ok(()) }\n";
  private static final String PUBLIC_FN = "pub fn f() {}\n";
  private static final int LOW = 3;
  private static final int SCORE = 60;
  private static final int DEFAULT_BOOLS = 3;

  private static List<Integer> lines(
      final RustSyntaxCheck check,
      final String path,
      final String source
  ) {
    return check.matches(
        RustScopeFixtures.tree(source),
        null,
        new SourceUnit(path, AnalysisLanguage.RUST, source)
    ).stream().map(match -> match.span().startLine()).toList();
  }

  private static List<Integer> exported(final String lint, final String path, final String source) {
    return lines(new RustExportedCheck("m", lint), path, source);
  }

  @Test
  void theExportedLintsReportOnlyInTheLibraryRoot() {
    assertThat(exported("missing-safety-doc", "src/lib.rs", PUBLIC_UNSAFE)).containsExactly(1);
    assertThat(exported("missing-safety-doc", "lib.rs", PUBLIC_UNSAFE)).containsExactly(1);
    assertThat(exported("missing-safety-doc", "src/other.rs", PUBLIC_UNSAFE)).isEmpty();
    assertThat(exported("missing-safety-doc", "src/main.rs", PUBLIC_UNSAFE)).isEmpty();
    assertThat(exported("missing-errors-doc", "src/other.rs", PUBLIC_RESULT)).isEmpty();
    assertThat(exported("missing-inline-in-public-items", "src/other.rs", PUBLIC_FN)).isEmpty();
  }

  @Test
  void theExportedLintsRunWithoutAFileAndRejectAnUnknownLint() {
    final RustExportedCheck check = new RustExportedCheck("m", "missing-safety-doc");
    assertThat(check.matches(RustScopeFixtures.tree(PUBLIC_UNSAFE))).isEmpty();
    assertThatThrownBy(() -> new RustExportedCheck("m", "nope"))
        .isInstanceOf(IllegalArgumentException.class);
    assertThatThrownBy(() -> new RustNameCheck("m", "nope", 0))
        .isInstanceOf(IllegalArgumentException.class);
  }

  @Test
  void aPrivateModuleAndACfgItemAreNotKnownToBeExported() {
    final String source = "mod hidden { pub unsafe fn f() {} }\n"
        + "#[cfg(unix)]\npub unsafe fn g() {}\n"
        + "pub mod open { pub unsafe fn h() {} }\n";

    assertThat(exported("missing-safety-doc", "src/lib.rs", source)).containsExactly(LOW + 1);
  }

  @Test
  void aTraitImplOfAPrivateTraitIsNotExported() {
    final String source = "pub struct S;\ntrait Local { fn a(&self) {} }\n"
        + "impl Local for S { fn a(&self) {} }\n"
        + "pub trait Open { fn b(&self) {} }\n"
        + "impl Open for S { fn b(&self) {} }\n";

    assertThat(exported("missing-inline-in-public-items", "src/lib.rs", source))
        .containsExactly(LOW + 1, LOW + 2);
  }

  @Test
  void aTypeComplexityThresholdOverridesTheDefault() {
    final String source = "pub fn f(x: Vec<Vec<u8>>) {}\n";

    assertThat(lines(new RustTypeComplexityCheck("m", 0), "m.rs", source)).isEmpty();
    assertThat(lines(new RustTypeComplexityCheck("m", SCORE), "m.rs", source)).isEmpty();
    assertThat(lines(new RustTypeComplexityCheck("m", SCORE - 1), "m.rs", source))
        .containsExactly(1);
  }

  @Test
  void aFunctionPointerAndATraitObjectWeighMoreThanAPath() {
    final String source = "pub fn f(a: fn(u8) -> u8, b: &dyn Fn(u8) -> u8, c: extern \"C\" fn(u8)) {}\n";

    assertThat(lines(new RustTypeComplexityCheck("m", 1), "m.rs", source)).containsExactly(1, 1, 1);
    assertThat(lines(new RustTypeComplexityCheck("m", 20), "m.rs", source)).containsExactly(1, 1);
  }

  @Test
  void aCognitiveComplexityThresholdAndTheReturnTypeDecideWhatIsReported() {
    final String ifs = "pub fn f(x: u32) { if x > 1 {} if x > 2 {} if x > 3 {} }\n";
    final String exits = "pub fn g(x: Option<u8>) -> Option<u8> { x?; x?; x?; x?; x?; x?; Some(1) }\n";
    final String alias = "pub fn h(x: Option<u8>) -> Res { x?; x?; x?; x?; x?; x?; Ok(1) }\n";

    assertThat(lines(new RustCognitiveComplexityCheck("m", LOW), "m.rs", ifs)).containsExactly(1);
    assertThat(lines(new RustCognitiveComplexityCheck("m", LOW + 1), "m.rs", ifs)).isEmpty();
    assertThat(lines(new RustCognitiveComplexityCheck("m", LOW), "m.rs", exits)).containsExactly(1);
    assertThat(lines(new RustCognitiveComplexityCheck("m", LOW), "m.rs", alias)).isEmpty();
  }

  @Test
  void theBoolLimitOfTheNameLintsIsAnOption() {
    final String source = "pub struct S { a: bool, b: bool, c: u8 }\n"
        + "pub fn f(a: bool, b: bool, c: u8) {}\n";

    assertThat(
        lines(new RustNameCheck("m", "struct-excessive-bools", DEFAULT_BOOLS), "m.rs", source)
    )
        .isEmpty();
    assertThat(lines(new RustNameCheck("m", "struct-excessive-bools", 1), "m.rs", source))
        .containsExactly(1);
    assertThat(lines(new RustNameCheck("m", "fn-params-excessive-bools", 1), "m.rs", source))
        .containsExactly(2);
  }

  @Test
  void theModuleFileLintNeedsTheFileName() {
    final RustItemCheck check = new RustItemCheck("m", "mod-module-files");

    assertThat(lines(check, "mod.rs", PUBLIC_FN)).containsExactly(1);
    assertThat(lines(check, "src/a/mod.rs", PUBLIC_FN)).containsExactly(1);
    assertThat(lines(check, "src/a/amod.rs", PUBLIC_FN)).isEmpty();
    assertThat(lines(check, "crates/x/tests/common/mod.rs", PUBLIC_FN)).isEmpty();
    assertThat(lines(check, "tests/mod.rs", PUBLIC_FN)).isEmpty();
    assertThat(lines(check, "crates/x/src/tests/mod.rs", PUBLIC_FN)).containsExactly(1);
    assertThat(check.matches(RustScopeFixtures.tree(PUBLIC_FN))).isEmpty();
  }

  @Test
  void anAssertionWithNamedOrNonExpressionArgumentsIsLeftAlone() {
    final RustAssertCheck check = new RustAssertCheck("m");

    assertThat(lines(check, "m.rs", "fn f(x: bool) { assert!(x); }\n")).containsExactly(1);
    assertThat(lines(check, "m.rs", "fn f(x: bool) { assert!(x, \"m\"); }\n")).isEmpty();
    assertThat(lines(check, "m.rs", "fn f(x: u8) { assert_eq!(x, 1, \"m\"); }\n")).isEmpty();
    assertThat(lines(check, "m.rs", "fn f(x: u8) { std::assert_eq!(x, 1); }\n")).containsExactly(1);
  }

  @Test
  void aBitwiseOperandIsReportedOnEitherSideAndOnlyWhenDecimal() {
    final RustBitwiseOperandCheck check = new RustBitwiseOperandCheck("m");

    assertThat(lines(check, "m.rs", "fn f(x: u32) { x & 10; 10u32 | x; x ^= 12; }\n")).hasSize(LOW);
    assertThat(
        lines(check, "m.rs", "fn f(x: u32) { x & 0x10; x & 8; x & 7; x + 10; }\n")
    ).isEmpty();
  }
}
