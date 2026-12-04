package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports an {@code unsafe} block that holds nothing that could need it: no call, method call,
 * macro call, dereference, field access, or name that is not a local variable of the function (a
 * static, a path, a function). An inner {@code unsafe} block, and a nested item, are not counted for
 * the outer block, so a block whose only unsafe code sits in an inner block is reported.
 */
public final class RustUnusedUnsafeCheck extends RustSyntaxCheck {
  private static final String UNSAFE_BLOCK = "unsafeBlockExpression";
  private static final String PATH = "pathExpression";
  private static final String CALL_OPEN = "(";
  private static final Set<String> MACROS = Set.of("macroInvocation", "macroInvocationSemi");
  private static final Set<String> ITEMS = Set.of(RustKinds.FUNCTION, RustKinds.VIS_ITEM);

  /** Creates the check with the message of each finding. */
  public RustUnusedUnsafeCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return blocks(root, root).toList();
  }

  /** The {@code unsafe} blocks below {@code node}, with the locals of the function around them. */
  private static Stream<Span> blocks(final SyntaxNode node, final SyntaxNode function) {
    final SyntaxNode scope = RustKinds.FUNCTION.equals(node.kind()) ? node : function;
    final Stream<Span> own =
        UNSAFE_BLOCK.equals(node.kind()) && !candidates(node, locals(scope), true)
            ? RustLeaves.of(node).findFirst().map(SyntaxNode::span).stream()
            : Stream.empty();
    return Stream.concat(own, node.children().stream().flatMap(child -> blocks(child, scope)));
  }

  /** The names that a function binds: its parameters, its {@code let}s and its closure params. */
  private static Set<String> locals(final SyntaxNode function) {
    final Set<String> names = new HashSet<>();
    walk(function)
        .filter(node -> RustKinds.IDENTIFIER_PATTERN.equals(node.kind()))
        .map(node -> RustTrees.child(node, RustKinds.IDENTIFIER))
        .filter(java.util.Objects::nonNull)
        .forEach(identifier -> names.add(RustTrees.name(identifier)));
    return names;
  }

  /** Whether {@code node} holds something that may need {@code unsafe}, outside inner blocks. */
  private static boolean candidates(
      final SyntaxNode node,
      final Set<String> locals,
      final boolean top
  ) {
    if (!top && (UNSAFE_BLOCK.equals(node.kind()) || ITEMS.contains(node.kind()))) {
      return false;
    }
    return risky(node, locals)
        || node.children().stream().anyMatch(child -> candidates(child, locals, false));
  }

  private static boolean risky(final SyntaxNode node, final Set<String> locals) {
    if (MACROS.contains(node.kind())) {
      return true;
    }
    if (PATH.equals(node.kind())) {
      return !locals.contains(RustTrees.text(node));
    }
    if (!RustKinds.EXPRESSION.equals(node.kind()) || node.children().isEmpty()) {
      return false;
    }
    final List<SyntaxNode> parts = node.children();
    final String first = RustLeaves.text(RustLeaves.of(parts.get(0)).findFirst().orElse(node));
    final boolean dereference = "*".equals(first) && parts.get(0).children().isEmpty();
    final boolean call = parts.size() > 1 && CALL_OPEN.equals(RustLeaves.text(parts.get(1)));
    final boolean member = parts.size() > 1 && ".".equals(RustLeaves.text(parts.get(1)));
    return dereference || call || member;
  }
}
