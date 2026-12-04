package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import java.util.List;
import org.junit.jupiter.api.Test;

/** The behavior of the exported-item lints that the catalog fixtures do not show. */
class RustExportedChecksTest {
  private static final String PUBLIC_UNSAFE = "pub unsafe fn f() {}\n";
  private static final String PUBLIC_RESULT = "pub fn f() -> Result<(), ()> { Ok(()) }\n";
  private static final String PUBLIC_FN = "pub fn f() {}\n";
  private static final int LOW = 3;

  private static List<Integer> exported(final String lint, final String path, final String source) {
    return RustCheckLines.lines(new RustExportedCheck("m", lint), path, source);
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
}
