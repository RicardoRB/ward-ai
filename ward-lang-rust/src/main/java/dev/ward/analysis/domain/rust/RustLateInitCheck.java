package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import java.util.stream.IntStream;

/**
 * Reports {@code let x;} whose next statement gives {@code x} its value: {@code x = value;}, or an
 * {@code if} / {@code else} chain with a final {@code else} in which every branch ends with {@code
 * x = value;} and mentions {@code x} nowhere else (nor do the conditions): the {@code let} can take
 * the value, or the {@code if}, directly.
 */
public final class RustLateInitCheck extends RustSyntaxCheck {
  private static final String IF = "ifExpression";

  /** Creates the check with the message of each finding. */
  public RustLateInitCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> late(code(statements)).stream())
        .toList();
  }

  private static List<Span> late(final List<SyntaxNode> statements) {
    return IntStream.range(0, statements.size() - 1)
        .filter(index -> assignedNext(statements.get(index), statements.get(index + 1)))
        .mapToObj(index -> statements.get(index).span())
        .toList();
  }

  private static boolean assignedNext(final SyntaxNode declaration, final SyntaxNode next) {
    final Optional<RustLets.Let> let = RustLets.simple(declaration);
    if (let.isEmpty() || let.get().init() != null || let.get().mutable()) {
      return false;
    }
    final String name = let.get().name();
    return directAssignment(next, name) || branchAssignments(next, name);
  }

  private static boolean directAssignment(final SyntaxNode statement, final String name) {
    return assigns(RustLoops.text(statement), name) && RustNames.mentions(statement, name) == 1;
  }

  private static boolean assigns(final String text, final String name) {
    return Pattern.compile("^" + Pattern.quote(name) + "=.+$").matcher(text).matches();
  }

  private static boolean branchAssignments(final SyntaxNode statement, final String name) {
    final SyntaxNode chain = RustTrees.find(statement, IF);
    if (chain == null || !RustTrees.text(chain).equals(RustLoops.text(statement))) {
      return false;
    }
    final List<SyntaxNode> blocks = new ArrayList<>();
    final List<SyntaxNode> conditions = new ArrayList<>();
    if (!collect(chain, blocks, conditions)) {
      return false;
    }
    return conditions.stream().allMatch(condition -> RustNames.mentions(condition, name) == 0)
        && blocks.stream().allMatch(block -> endsWithAssignment(block, name));
  }

  private static boolean collect(
      final SyntaxNode chain,
      final List<SyntaxNode> blocks,
      final List<SyntaxNode> conditions
  ) {
    SyntaxNode branch = chain;
    while (branch != null) {
      conditions.add(RustTrees.child(branch, RustKinds.EXPRESSION));
      final List<SyntaxNode> own = RustTrees.children(branch, RustKinds.BLOCK);
      blocks.addAll(own);
      final SyntaxNode next = RustTrees.child(branch, IF);
      if (next == null) {
        return own.size() == 2;
      }
      branch = next;
    }
    return false;
  }

  private static boolean endsWithAssignment(final SyntaxNode block, final String name) {
    final List<SyntaxNode> statements = RustLoops.statements(block);
    if (statements.isEmpty()) {
      return false;
    }
    final SyntaxNode last = statements.get(statements.size() - 1);
    return assigns(RustLoops.text(last), name) && RustNames.mentions(block, name) == 1;
  }
}
