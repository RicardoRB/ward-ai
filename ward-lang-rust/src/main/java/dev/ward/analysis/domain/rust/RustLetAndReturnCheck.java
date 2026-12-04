package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;

/**
 * Reports a block that ends with {@code let x = value;} and the tail expression {@code x}: the
 * value can be the tail itself. A value that calls a method on the result of a call or of {@code
 * ?} is left alone, since the temporary it creates may borrow a local that the {@code let} outlives,
 * as is a {@code let} that has a type or an attribute: the type may be what lets the value infer.
 */
public final class RustLetAndReturnCheck extends RustSyntaxCheck {
  private static final int PARTS_OF_CALL = 3;
  private static final int RECEIVER = 0;
  private static final String ATTRIBUTE = "outerAttribute";
  private static final int SEPARATOR = 1;

  /** Creates the check with the message of each finding. */
  public RustLetAndReturnCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .map(statements -> returned(code(statements)))
        .flatMap(Optional::stream)
        .toList();
  }

  private static Optional<Span> returned(final List<SyntaxNode> statements) {
    final int last = statements.size() - 1;
    if (last < 1 || !RustKinds.EXPRESSION.equals(statements.get(last).kind())) {
      return Optional.empty();
    }
    final Optional<RustLets.Let> let = RustLets.simple(statements.get(last - 1));
    if (let.isEmpty() || let.get().init() == null || annotated(let.get())
        || attributed(statements.get(last - 1))) {
      return Optional.empty();
    }
    final boolean same = let.get().name().equals(RustTrees.text(statements.get(last)));
    return same && quiet(let.get().init())
        ? Optional.of(statements.get(last).span())
        : Optional.empty();
  }

  private static boolean annotated(final RustLets.Let let) {
    return let.type() != null && !let.type().isEmpty();
  }

  private static boolean attributed(final SyntaxNode statement) {
    final SyntaxNode let = RustTrees.child(statement, "letStatement");
    return !RustTrees.children(statement, ATTRIBUTE).isEmpty()
        || let != null && !RustTrees.children(let, ATTRIBUTE).isEmpty();
  }

  private static boolean quiet(final SyntaxNode init) {
    return walk(init).noneMatch(RustLetAndReturnCheck::callsOnTemporary);
  }

  private static boolean callsOnTemporary(final SyntaxNode node) {
    if (!RustKinds.EXPRESSION.equals(node.kind())) {
      return false;
    }
    final List<SyntaxNode> parts = code(node);
    if (parts.size() < PARTS_OF_CALL || !RustKinds.DOT.equals(parts.get(SEPARATOR).kind())) {
      return false;
    }
    final String receiver = RustTrees.text(parts.get(RECEIVER));
    return receiver.endsWith(")") || receiver.endsWith("?") || receiver.endsWith("]");
  }
}
