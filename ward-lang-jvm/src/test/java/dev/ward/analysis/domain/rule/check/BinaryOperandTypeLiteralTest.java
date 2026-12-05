package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.FlowView;
import dev.ward.analysis.domain.rule.ScopeView;
import dev.ward.analysis.domain.types.ConstantValue;
import dev.ward.analysis.domain.types.SpanFacts;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.math.BigInteger;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.junit.jupiter.api.Test;

class BinaryOperandTypeLiteralTest {
  private static final int RIGHT = 3;
  private static final UnitTypeFacts INT =
      CorrectnessTrees.table(1, CorrectnessTrees.facts(CorrectnessTrees.type("int", true)));
  private static final BinaryOperandTypeCheck INT_RANGE =
      new BinaryOperandTypeCheck(
          Set.of("=="),
          Map.of(
              "int",
              new BinaryOperandTypeCheck.Range(
                  Optional.of(BigInteger.valueOf(Integer.MIN_VALUE)),
                  Optional.of(BigInteger.valueOf(Integer.MAX_VALUE))
              )
          ),
          false,
          false,
          "message"
      );

  private static SyntaxNode binary(final String operator, final String right) {
    return CorrectnessTrees.node(
        "expression",
        1,
        CorrectnessTrees.expression("i", 1),
        CorrectnessTrees.leaf("OP", operator, 2),
        CorrectnessTrees.expression(right, RIGHT)
    );
  }

  private static boolean reported(final String literal) {
    return !INT_RANGE
        .matches(binary("==", literal), FlowView.NONE, ScopeView.NONE, INT, Calls.UNIT)
        .isEmpty();
  }

  private static SpanFacts constant(final long value) {
    return new SpanFacts(
        CorrectnessTrees.type("byte", true),
        null,
        null,
        java.util.List.of(),
        java.util.List.of(),
        java.util.List.of(),
        java.util.List.of(),
        new ConstantValue(value),
        null
    );
  }

  @Test
  void anIntLiteralWithoutSuffixTakesItsValueFromTwosComplement() {
    assertThat(reported("0xCAFEBABE")).isFalse();
    assertThat(reported("0x80000000")).isFalse();
    assertThat(reported("-0x80000000")).isFalse();
    assertThat(reported("037777777777")).isFalse();
    assertThat(reported("0b10000000_00000000_00000000_00000000")).isFalse();
    assertThat(reported("0XFFFFFFFF")).isFalse();
  }

  @Test
  void aLongLiteralKeepsItsFullValue() {
    assertThat(reported("0xFFFFFFFFL")).isTrue();
    assertThat(reported("0x1_0000_0000L")).isTrue();
    assertThat(reported("0x7FFFFFFFL")).isFalse();
    assertThat(reported("0xFFFFFFFFFFFFFFFFL")).isFalse();
    assertThat(reported("-2147483649L")).isTrue();
    assertThat(reported("4294967296L")).isTrue();
    assertThat(reported("0100000000000L")).isTrue();
  }

  @Test
  void aSingleZeroIsDecimalAndNotALiteralIsIgnored() {
    assertThat(reported("0")).isFalse();
    assertThat(reported("0b")).isFalse();
    assertThat(reported("0b12")).isFalse();
    assertThat(reported("08")).isFalse();
  }

  @Test
  void constantsThatAreNotNegativeAreSkippedOnlyWhenAsked() {
    final BinaryOperandTypeCheck skipping =
        new BinaryOperandTypeCheck(
            Set.of("|"),
            Map.of("byte", BinaryOperandTypeCheck.Range.ANY),
            false,
            true,
            "message"
        );
    final SyntaxNode or = binary("|", "j");
    final UnitTypeFacts positive = CorrectnessTrees.table(1, constant(1), RIGHT, constant(2));
    final UnitTypeFacts negative = CorrectnessTrees.table(1, constant(-128), RIGHT, constant(2));
    final UnitTypeFacts onlyLeft = CorrectnessTrees.table(1, constant(1));

    assertThat(skipping.matches(or, FlowView.NONE, ScopeView.NONE, positive, Calls.UNIT)).isEmpty();
    assertThat(skipping.matches(or, FlowView.NONE, ScopeView.NONE, negative, Calls.UNIT))
        .hasSize(1);
    assertThat(skipping.matches(or, FlowView.NONE, ScopeView.NONE, onlyLeft, Calls.UNIT))
        .hasSize(1);
    assertThat(
        skipping.matches(
            binary("|", "2"),
            FlowView.NONE,
            ScopeView.NONE,
            CorrectnessTrees.table(1, constant(1)),
            Calls.UNIT
        )
    )
        .isEmpty();
  }
}
