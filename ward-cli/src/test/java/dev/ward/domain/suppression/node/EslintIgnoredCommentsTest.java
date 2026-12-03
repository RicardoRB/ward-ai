package dev.ward.domain.suppression.node;

import static dev.ward.domain.suppression.node.EslintReads.ts;
import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.suppression.Suppression;
import java.util.List;
import org.junit.jupiter.api.Test;

class EslintIgnoredCommentsTest {
  private static final int DIRECTIVE_LINE = 5;

  @Test
  void aSuppressionThatNamesNoRuleIsNotHonored() {
    assertThat(ts("// eslint-disable-next-line", "a == b;")).isEmpty();
    assertThat(ts("/* eslint-disable */", "a == b;")).isEmpty();
    assertThat(ts("a == b; // eslint-disable-line -- because")).isEmpty();
  }

  @Test
  void aRuleOfAnotherPluginSuppressesNothing() {
    assertThat(ts("// eslint-disable-next-line react/no-danger", "x;")).isEmpty();
    assertThat(ts("// eslint-disable-next-line Not_A_Rule", "x;")).isEmpty();
  }

  @Test
  void aDirectiveInsideAStringIsNotAComment() {
    assertThat(
        ts(
            "const a = \"// eslint-disable-next-line eqeqeq\";",
            "const b = '/* eslint-disable eqeqeq */';",
            "const c = `",
            "// eslint-disable-line eqeqeq",
            "`;",
            "const d = 'it\\'s // eslint-disable-line eqeqeq';"
        )
    ).isEmpty();
  }

  @Test
  void linesAreCountedAcrossTemplatesAndBlockComments() {
    final List<Suppression> found =
        ts(
            "const t = `a",
            "b`;",
            "/* one",
            "two */",
            "// eslint-disable-next-line eqeqeq",
            "a == b;"
        );
    assertThat(found).hasSize(1);
    assertThat(found.get(0).line()).isEqualTo(DIRECTIVE_LINE);
    assertThat(found.get(0).fromLine()).isEqualTo(DIRECTIVE_LINE + 1);
  }

  @Test
  void aMultiLineBlockCannotCarryALineDirective() {
    assertThat(ts("/* eslint-disable-next-line eqeqeq", "*/", "a == b;")).isEmpty();
  }

  @Test
  void anUnclosedBlockCommentAndAnUnterminatedStringDoNotFail() {
    assertThat(ts("/* eslint-disable-next-line eqeqeq")).isEmpty();
    assertThat(ts("const a = 'oops", "// eslint-disable-next-line eqeqeq", "a == b;")).hasSize(1);
  }

  @Test
  void aCommentThatOnlyMentionsADirectiveIsNotOne() {
    assertThat(ts("// see eslint-disable-next-line eqeqeq", "// eslint-disable-nextline x"))
        .isEmpty();
  }
}
