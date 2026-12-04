package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;

/**
 * Reports a {@code for x in it { if cond { return Some(x); } }} loop that is followed by the tail
 * expression {@code None}: {@code it.find(..)} returns the first item that meets the condition.
 * A condition that returns, breaks, continues or uses {@code ?} is left alone.
 */
public final class RustFindLoopCheck extends RustSyntaxCheck {
  /** Creates the check with the message of each finding. */
  public RustFindLoopCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> finds(code(statements)).stream())
        .toList();
  }

  private static List<Span> finds(final List<SyntaxNode> statements) {
    final int last = statements.size() - 1;
    if (last < 1 || !RustKinds.EXPRESSION.equals(statements.get(last).kind())) {
      return List.of();
    }
    final Optional<RustLoops.ForLoop> loop = RustLoops.forLoop(statements.get(last - 1));
    return loop.isPresent()
        && "None".equals(RustTrees.text(statements.get(last)))
        && returnsItem(loop.get())
        ? List.of(loop.get().node().span())
        : List.of();
  }

  private static boolean returnsItem(final RustLoops.ForLoop loop) {
    final List<SyntaxNode> body = RustLoops.statements(loop.body());
    if (loop.pattern() == null || body.size() != 1) {
      return false;
    }
    final String item = RustTrees.text(loop.pattern());
    final SyntaxNode branch = RustTrees.find(body.get(0), "ifExpression");
    return RustNames.isPlainName(item)
        && branch != null
        && RustTrees.text(branch).equals(RustLoops.text(body.get(0)))
        && Pattern.compile("^if[^{}?]+\\{returnSome\\(" + Pattern.quote(item) + "\\);?\\}$")
            .matcher(RustTrees.text(branch)).matches();
  }
}
