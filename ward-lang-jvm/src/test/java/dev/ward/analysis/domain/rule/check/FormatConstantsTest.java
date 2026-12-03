package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.util.Map;
import org.junit.jupiter.api.Test;

class FormatConstantsTest {
  private static Map<String, String> constants(final String body) {
    final SourceUnit unit =
        new SourceUnit("A.java", AnalysisLanguage.JAVA, "class C {\n" + body + "}\n");
    return FormatConstants.of(new AntlrLanguageFrontend().parse(unit).tree());
  }

  @Test
  void aFinalFieldOfLiteralsIsReadAsItsSourceText() {
    assertThat(
        constants("  static final String A = \"%s\" + \" %d\";\n  final String B = \"x\";\n")
    )
        .containsEntry("A", "%s %d")
        .containsEntry("B", "x");
  }

  @Test
  void aFieldThatIsNotFinalOrNotLiteralsIsNotRead() {
    assertThat(
        constants(
            "  static String A = \"%s\";\n  static final String B = p() + \"%s\";\n"
                + "  static final int C = 1;\n"
        )
    )
        .isEmpty();
  }

  @Test
  void aNameDeclaredAgainAsAParameterOrLocalIsNotRead() {
    assertThat(
        constants(
            "  static final String A = \"%s\";\n  void m(String A) {}\n"
                + "  static final String B = \"%s\";\n  void n() { String B = null; }\n"
        )
    )
        .isEmpty();
  }

  @Test
  void aPlusInsideALiteralIsNotAConcatenation() {
    assertThat(FormatConstants.value("\"a + b\"")).contains("a + b");
    assertThat(FormatConstants.value("\"a\" + 1")).isEmpty();
  }
}
