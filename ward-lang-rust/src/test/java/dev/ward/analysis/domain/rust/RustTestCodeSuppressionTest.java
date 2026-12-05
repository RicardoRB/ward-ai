package dev.ward.analysis.domain.rust;

import static dev.ward.analysis.domain.rust.RustSuppressionTest.hides;
import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;

/** Test code, under {@code #[cfg(test)]}, {@code #[test]} or a tests directory, is exempt. */
class RustTestCodeSuppressionTest {
  private static final String LIB = "src/lib.rs";
  private static final String UNWRAP = "ward:rust/unwrap-used";

  @Test
  void aCfgAllThatRequiresTestIsTestCodeAndACfgAnyIsNot() {
    final String all = "#[cfg(all(test, not(loom)))]\nmod t { fn f() { x.unwrap(); } }\n";
    final String last = "#[cfg(all(not(loom), test))]\nmod t { fn f() { x.unwrap(); } }\n";
    final String any = "#[cfg(any(test, loom))]\nmod t { fn f() { x.unwrap(); } }\n";
    final String nested = "#[cfg(all(not(test), loom))]\nmod t { fn f() { x.unwrap(); } }\n";

    assertThat(hides(LIB, all, UNWRAP)).isTrue();
    assertThat(hides(LIB, last, UNWRAP)).isTrue();
    assertThat(hides(LIB, any, UNWRAP)).isFalse();
    assertThat(hides(LIB, nested, UNWRAP)).isFalse();
  }

  @Test
  void testCodeIsExemptFromTheRulesThatPanicOrPrintOnPurpose() {
    final String module = "#[cfg(test)]\nmod t { fn f() { x.unwrap(); } }\n";
    final String function = "#[test]\nfn f() { x.unwrap(); }\n";
    final String library = "fn f() { x.unwrap(); }\n";

    assertThat(hides(LIB, module, UNWRAP)).isTrue();
    assertThat(hides(LIB, function, "ward:rust/panic")).isTrue();
    assertThat(hides("tests/api.rs", library, UNWRAP)).isTrue();
    assertThat(hides("src/fs/file/tests.rs", library, UNWRAP)).isTrue();
    assertThat(hides("src/fs/file/contests.rs", library, UNWRAP)).isFalse();
    assertThat(hides(LIB, library, UNWRAP)).isFalse();
  }

  @Test
  void testCodeIsNotExemptFromOtherRules() {
    final String module = "#[cfg(test)]\nmod t { fn f() { x.unwrap(); } }\n";

    assertThat(hides(LIB, module, "ward:rust/too-many-arguments")).isFalse();
    assertThat(hides("tests/api.rs", module, "ward:rust/todo")).isFalse();
  }

  @Test
  void aCfgThatIsNotTestIsNotTestCode() {
    final String source = "#[cfg(not(test))]\nfn f() { x.unwrap(); }\n";

    assertThat(hides(LIB, source, UNWRAP)).isFalse();
  }

  @Test
  void testCodeIsExemptFromTheCommandAndPathInjectionRules() {
    final String module = "#[cfg(test)]\nmod t { fn f() { x.unwrap(); } }\n";
    final String library = "fn f() { x.unwrap(); }\n";

    assertThat(hides(LIB, module, "ward:rust/command-injection")).isTrue();
    assertThat(hides("tests/e2e.rs", library, "ward:rust/path-injection")).isTrue();
    assertThat(hides(LIB, library, "ward:rust/command-injection")).isFalse();
    assertThat(hides("tests/e2e.rs", library, "ward:rust/sql-injection")).isFalse();
  }
}
