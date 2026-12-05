package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;

class ShiftOfSumCheckTest {
  private static final int OPERATOR = 2;
  private static final int RIGHT = 3;
  private static final ShiftOfSumCheck CHECK = new ShiftOfSumCheck("{value} message");

  private static SyntaxNode binary(
      final SyntaxNode left,
      final String operator,
      final SyntaxNode right
  ) {
    return CorrectnessTrees.node(
        "expression",
        1,
        left,
        CorrectnessTrees.leaf("OP", operator, OPERATOR),
        right
    );
  }

  private static List<RuleMatch> run(final SyntaxNode root) {
    return CHECK.matches(root);
  }

  @Test
  void aShiftByASumOrDifferenceIsReportedWithTheText() {
    final SyntaxNode sum =
        binary(
            CorrectnessTrees.expression("x", 1),
            "<<",
            binary(
                CorrectnessTrees.expression("2", RIGHT),
                "+",
                CorrectnessTrees.expression("1", RIGHT)
            )
        );
    final SyntaxNode difference =
        binary(
            CorrectnessTrees.expression("x", 1),
            ">>>",
            binary(
                CorrectnessTrees.expression("w", RIGHT),
                "-",
                CorrectnessTrees.expression("1", RIGHT)
            )
        );

    assertThat(run(sum)).hasSize(1);
    assertThat(run(sum).get(0).message()).isEqualTo("x<<2+1 message");
    assertThat(run(difference)).hasSize(1);
  }

  @Test
  void aShiftByAnythingElseIsNotReported() {
    final SyntaxNode parenthesized =
        binary(
            CorrectnessTrees.expression("x", 1),
            "<<",
            CorrectnessTrees.node(
                "expression",
                RIGHT,
                CorrectnessTrees.leaf("LP", "(", RIGHT),
                CorrectnessTrees.expression("w", RIGHT),
                CorrectnessTrees.leaf("RP", ")", RIGHT)
            )
        );
    final SyntaxNode negative =
        binary(
            CorrectnessTrees.expression("x", 1),
            "<<",
            CorrectnessTrees.node(
                "expression",
                RIGHT,
                CorrectnessTrees.leaf("MINUS", "-", RIGHT),
                CorrectnessTrees.expression("1", RIGHT)
            )
        );
    final SyntaxNode plain =
        binary(CorrectnessTrees.expression("x", 1), "<<", CorrectnessTrees.expression("1", RIGHT));

    assertThat(run(parenthesized)).isEmpty();
    assertThat(run(negative)).isEmpty();
    assertThat(run(plain)).isEmpty();
  }

  @Test
  void shiftCharactersInsideStringLiteralsAreNotShifts() {
    final SyntaxNode frame =
        binary(
            CorrectnessTrees.expression("\"<<\"", 1),
            "+",
            binary(
                CorrectnessTrees.expression("title", RIGHT),
                "+",
                CorrectnessTrees.expression("\">>\"", RIGHT)
            )
        );

    assertThat(run(frame)).isEmpty();
  }

  @Test
  void twoTokenShiftOperatorsAreJoined() {
    final SyntaxNode shift =
        CorrectnessTrees.node(
            "expression",
            1,
            CorrectnessTrees.expression("x", 1),
            CorrectnessTrees.leaf("GT", ">", OPERATOR),
            CorrectnessTrees.leaf("GT", ">", OPERATOR),
            binary(
                CorrectnessTrees.expression("w", RIGHT),
                "+",
                CorrectnessTrees.expression("1", RIGHT)
            )
        );

    assertThat(run(shift)).hasSize(1);
  }
}
