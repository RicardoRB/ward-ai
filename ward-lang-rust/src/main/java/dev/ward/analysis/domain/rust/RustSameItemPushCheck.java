package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports a {@code for _ in ..} loop whose whole body is {@code v.push(item);}, where {@code v} is
 * a {@code Vec} that the source states and {@code item} is a literal, a constant, or a name that
 * the function binds once, without {@code mut}, before the loop: every pass pushes the same value,
 * so {@code vec![item; n]}, {@code resize} or {@code extend} says it.
 */
public final class RustSameItemPushCheck extends RustTypedCheck {
  private static final Pattern PUSH = Pattern.compile("^(\\w+)\\.push\\((.+)\\)$");
  private static final Pattern LITERAL =
      Pattern.compile(
          "^(?:-?\\d[\\w.]*|\"(?:[^\"\\\\]|\\\\.)*\"|'(?:[^'\\\\]|\\\\.)+'|true|false)$"
      );
  private static final Pattern CONSTANT = Pattern.compile("^[A-Z][A-Z0-9_]*$");
  private static final String IGNORED = "_";

  /** Creates the check with the message of each finding. */
  public RustSameItemPushCheck(final String message) {
    super(message);
  }

  @Override
  Span target(final SyntaxNode node, final Scope scope) {
    if (!RustLoops.FOR.equals(node.kind())) {
      return null;
    }
    final SyntaxNode pattern = RustTrees.child(node, RustKinds.PATTERN);
    final List<SyntaxNode> body = RustLoops.statements(RustTrees.child(node, RustKinds.BLOCK));
    if (pattern == null || body.size() != 1 || !IGNORED.equals(RustTrees.text(pattern))) {
      return null;
    }
    final Matcher push = PUSH.matcher(RustLoops.text(body.get(0)));
    if (!push.matches() || !isVec(push.group(1), scope) || !constant(push.group(2), node, scope)) {
      return null;
    }
    return body.get(0).span();
  }

  private static boolean isVec(final String name, final Scope scope) {
    return RustTypeNames.SEQUENCE.equals(scope.receiver(name, "").type());
  }

  private static boolean constant(final String item, final SyntaxNode loop, final Scope scope) {
    if (LITERAL.matcher(item).matches() || CONSTANT.matcher(item).matches()) {
      return true;
    }
    final SyntaxNode function = RustLoops.enclosingFunction(scope.root(), loop);
    return RustNames.isPlainName(item)
        && function != null
        && new RustLoopBindings(function).only(item)
            .filter(binding -> !binding.mutable() && declaredBefore(binding, loop))
            .isPresent();
  }

  private static boolean declaredBefore(
      final RustLoopBindings.Binding binding,
      final SyntaxNode loop
  ) {
    return binding.init() == null
        || binding.init().span().startOffset() < loop.span().startOffset();
  }
}
