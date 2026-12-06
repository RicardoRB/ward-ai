package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Objects;
import java.util.stream.Stream;

/**
 * Reads the writes to local variables inside the guarded operands of {@code &&}, {@code ||} and
 * {@code ?:}. The operand may or may not run, so each such variable holds an unknown value after
 * the expression, and no later dereference of it is reported as a dereference of null.
 */
final class NullGuardedWrites {
  private NullGuardedWrites() {}

  /** Returns a kill of every local variable that the operands assign. */
  static List<NullEvent> kills(final NullOperands operands, final List<SyntaxNode> guarded) {
    return guarded.stream()
        .flatMap(
            operand -> Stream.concat(Stream.of(operand), SyntaxWalk.descendants(operand).stream())
        )
        .filter(Assignments::isAssignment)
        .map(assignment -> operands.local(assignment.children().get(0).span()))
        .filter(Objects::nonNull)
        .distinct()
        .map(NullEvent::kill)
        .toList();
  }
}
