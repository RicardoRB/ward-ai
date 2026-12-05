package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Pattern;

/**
 * Reports a {@code for x in it} loop whose whole body is {@code if let Some(y) = x { .. }} (or
 * {@code Ok(y)}) with no {@code else} branch, where the body never mentions {@code x} again:
 * {@code it.flatten()} yields the {@code y} directly.
 */
public final class RustManualFlattenCheck extends RustSyntaxCheck {
  private static final String IF = "ifExpression";
  private static final Pattern PATTERN = Pattern.compile("^(?:Some|Ok)\\(.+\\)$");

  /** Creates the check with the message of each finding. */
  public RustManualFlattenCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustLoops.FOR.equals(node.kind()))
        .filter(RustManualFlattenCheck::flattens)
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean flattens(final SyntaxNode loop) {
    final SyntaxNode pattern = RustTrees.child(loop, RustKinds.PATTERN);
    final List<SyntaxNode> statements = RustLoops.statements(
        RustTrees.child(loop, RustKinds.BLOCK)
    );
    if (pattern == null || statements.size() != 1 || !RustNames.isPlainName(
        RustTrees.text(pattern)
    )) {
      return false;
    }
    final SyntaxNode branch = RustTrees.find(statements.get(0), IF);
    return branch != null
        && RustTrees.text(branch).equals(RustLoops.text(statements.get(0)))
        && unwrapsItem(branch, RustTrees.text(pattern));
  }

  private static boolean unwrapsItem(final SyntaxNode branch, final String item) {
    final SyntaxNode condition = RustTrees.child(branch, RustKinds.EXPRESSION);
    final SyntaxNode body = RustTrees.child(branch, RustKinds.BLOCK);
    final SyntaxNode matched = condition == null ? null : RustTrees.child(
        condition,
        RustKinds.PATTERN
    );
    final SyntaxNode source = condition == null ? null : RustTrees.child(
        condition,
        RustKinds.EXPRESSION
    );
    return matched != null
        && source != null
        && body != null
        && PATTERN.matcher(RustTrees.text(matched)).matches()
        && RustTrees.text(source).equals(item)
        && code(branch).stream().noneMatch(part -> RustKinds.ELSE.equals(part.kind()))
        && RustNames.mentions(body, item) == 0;
  }
}
