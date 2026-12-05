package dev.ward.domain.config;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;

/** Brace alternation in partial path patterns. */
class PathPatternTest {
  private static final String FORMAT = "**/*.{java,kt,rs}";

  @Test
  void braceAlternativesMatchEachExtension() {
    assertThat(PathPattern.of(FORMAT).matches("ward-cli/src/WardApplication.java")).isTrue();
    assertThat(PathPattern.of(FORMAT).matches("crates/ward/src/lib.rs")).isTrue();
    assertThat(PathPattern.of(FORMAT).matches("lib.kt")).isTrue();
  }

  @Test
  void braceAlternativesRejectOtherExtensions() {
    assertThat(PathPattern.of(FORMAT).matches("README.md")).isFalse();
    assertThat(PathPattern.of(FORMAT).matches("a/b.javax")).isFalse();
  }

  @Test
  void nestedAndDirectoryBracesExpand() {
    assertThat(PathPattern.of("{src,test}/**/*.{a,b{c,d}}").matches("test/x/y.bd")).isTrue();
    assertThat(PathPattern.of("{src,test}/**/*.{a,b{c,d}}").matches("main/x.a")).isFalse();
  }

  @Test
  void unbalancedBraceIsLiteral() {
    assertThat(PathPattern.of("a{b").matches("a{b")).isTrue();
  }
}
