package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code while !v.is_empty() { let x = v.pop().unwrap(); .. }} where {@code v} is a
 * {@code Vec} that the source states and the {@code pop} is the first statement of the body: {@code
 * while let Some(x) = v.pop()} loops the same way.
 */
public final class RustManualWhileLetSomeCheck extends RustTypedCheck {
  private static final Pattern EMPTY = Pattern.compile("^!(\\w+)\\.is_empty\\(\\)$");

  /** Creates the check with the message of each finding. */
  public RustManualWhileLetSomeCheck(final String message) {
    super(message);
  }

  @Override
  Span target(final SyntaxNode node, final Scope scope) {
    if (!RustLoops.WHILE.equals(node.kind())) {
      return null;
    }
    final SyntaxNode condition = RustTrees.child(node, RustKinds.EXPRESSION);
    final List<SyntaxNode> body = RustLoops.statements(RustTrees.child(node, RustKinds.BLOCK));
    if (condition == null || body.isEmpty()) {
      return null;
    }
    final Matcher empty = EMPTY.matcher(RustTrees.text(condition));
    if (!empty.matches() || !RustTypeNames.SEQUENCE.equals(
        scope.receiver(empty.group(1), "").type()
    )) {
      return null;
    }
    final Pattern pop =
        Pattern.compile(
            "^let[^=]+=" + Pattern.quote(
                empty.group(1)
            ) + "\\.pop\\(\\)\\.(?:unwrap\\(\\)|expect\\(.*\\));$"
        );
    return pop.matcher(RustTrees.text(body.get(0))).matches() ? body.get(0).span() : null;
  }
}
