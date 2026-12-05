package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class RustRegexSyntaxTest {
  @ParameterizedTest
  @ValueSource(
      strings = {
          "(",
          ")",
          "a)",
          "(a",
          "[a",
          "a[",
          "[[]",
          "*a",
          "+",
          "?a",
          "a|*",
          "(*a)",
          "{2}",
          "a{3,2}",
          "(?=a)",
          "(?!a)",
          "(?<=a)",
          "(?<!a)",
          "(?P=n)",
          "\\1",
          "\\0",
          "\\Z",
          "\\G",
          "\\y",
          "(?i)*",
          "[z-a]",
          "a\\",
          "[\\Z]",
          "(?x)a("
      }
  )
  void aPatternTheCrateRejectsIsInvalid(final String pattern) {
    final boolean verbose = pattern.startsWith("(?x)");
    assertThat(RustRegexSyntax.invalid(pattern, true)).isEqualTo(!verbose);
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
          "",
          "()",
          "(?:)",
          "a{2}",
          "a{1,}",
          "a{2,3}?",
          "a??",
          "a*?",
          "a**",
          "^*",
          "$+",
          "a|",
          "|a",
          "[]a]",
          "[^]a]",
          "[[:alpha:]]",
          "[a-z&&[^b]]",
          "[a-]",
          "[a--b]",
          "(?<n>a)",
          "(?P<n>a)",
          "(?i)a",
          "(?i:a)",
          "\\d+\\.\\w",
          "\\p{L}\\pL\\x41\\x{41}\\u{41}\\U00000041",
          "\\b{start}\\<\\>",
          "\\_\\-\\#",
          "a{",
          "[a-\\d]",
          "a{99999999999}",
          "a{5,3x}",
          "\\p{",
          "(?x) a ("
      }
  )
  void aPatternTheCrateAcceptsOrThatIsNotDecidedIsNotInvalid(final String pattern) {
    assertThat(RustRegexSyntax.invalid(pattern, true)).isFalse();
  }

  @ParameterizedTest
  @ValueSource(strings = {"(?=a)", "(?<!a)", "(?P=n)", "\\1", "\\Z", "\\G"})
  void lookAroundAndBackReferencesAreValidForACrateThatSupportsThem(final String pattern) {
    assertThat(RustRegexSyntax.invalid(pattern, false)).isFalse();
    assertThat(RustRegexSyntax.invalid(pattern + "(", false)).isTrue();
  }
}
