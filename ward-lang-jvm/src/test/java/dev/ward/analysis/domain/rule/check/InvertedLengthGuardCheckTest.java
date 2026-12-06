package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.List;
import org.junit.jupiter.api.Test;

class InvertedLengthGuardCheckTest {
  private static final InvertedLengthGuardCheck CHECK = new InvertedLengthGuardCheck("message");
  private static final String HEAD = "final class C {\n  String t(String s, int n) {\n";
  private static final String TAIL = "  }\n}\n";
  private static final String RETURN_S = "    return s;\n";

  private static List<String> run(final String body) {
    return new ParsedFacts(HEAD + body + TAIL).run(CHECK);
  }

  @Test
  void aCallInTheBranchOfAShorterStringIsReported() {
    assertThat(run("    if (s.length() < n) return s.substring(n);\n" + RETURN_S))
        .containsExactly("3:32");
    assertThat(run("    return n > s.length() ? s.substring(n) : s;\n")).hasSize(1);
    assertThat(run("    if (s.length() >= n) return s; else return s.substring(n);\n")).hasSize(1);
    assertThat(run("    if (s.length() <= n) return \"\" + s.charAt(n);\n" + RETURN_S)).hasSize(1);
  }

  @Test
  void aLocalThatHoldsTheLengthCountsAsTheLength() {
    final String held = "    int k = s.length();\n";
    final String guard = "    if (k < n) return s.substring(n);\n";
    assertThat(run(held + guard + RETURN_S)).hasSize(1);
    assertThat(run(held + "    k = 1;\n" + guard + RETURN_S)).isEmpty();
    assertThat(run("    int k;\n" + guard + RETURN_S)).isEmpty();
  }

  @Test
  void correctGuardsOtherCallsAndChangedNamesAreNotReported() {
    assertThat(run("    if (s.length() >= n) return s.substring(n);\n" + RETURN_S)).isEmpty();
    assertThat(run("    if (s.length() <= n) return s.substring(n);\n" + RETURN_S)).isEmpty();
    assertThat(run("    if (s.length() < n || n > 1) return s.substring(n);\n" + RETURN_S))
        .isEmpty();
    assertThat(run("    if (s.length() < n) return s.substring(n + 1);\n" + RETURN_S)).isEmpty();
    assertThat(run("    if (s.length() < n) { n = 0; return s.substring(n); }\n" + RETURN_S))
        .isEmpty();
    assertThat(run("    if (s.length() == n) return s.substring(n);\n" + RETURN_S)).isEmpty();
    assertThat(run("    if (s.trim().length() < n) return s.trim().substring(n);\n" + RETURN_S))
        .isEmpty();
    assertThat(run("    if (n < n) return s.substring(n);\n" + RETURN_S)).isEmpty();
  }
}
