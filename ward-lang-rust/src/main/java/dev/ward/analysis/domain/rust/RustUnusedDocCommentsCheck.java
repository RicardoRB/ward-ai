package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * Reports a run of {@code ///} doc comment lines that sits directly above a {@code let} statement
 * or an expression statement: rustdoc documents items only, so the comment is ignored. The finding
 * is at the first line of the run.
 */
public final class RustUnusedDocCommentsCheck extends RustSyntaxCheck {
  private static final String DOC = "///";
  private static final String NOT_DOC = "////";
  private static final Set<String> STATEMENTS = Set.of("letStatement", "expressionStatement");

  /** Creates the check with the message of each finding. */
  public RustUnusedDocCommentsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    if (unit == null) {
      return List.of();
    }
    final Set<Integer> starts =
        walk(root)
            .filter(node -> STATEMENTS.contains(node.kind()))
            .map(node -> node.span().startLine())
            .collect(java.util.stream.Collectors.toSet());
    final List<Span> found = new ArrayList<>();
    Span first = null;
    Span last = null;
    for (final Span comment : docs(root, unit)) {
      if (last == null || comment.startLine() != last.endLine() + 1) {
        report(found, first, last, starts);
        first = comment;
      }
      last = comment;
    }
    report(found, first, last, starts);
    return found;
  }

  private static void report(
      final List<Span> found,
      final Span first,
      final Span last,
      final Set<Integer> starts
  ) {
    if (first != null && starts.contains(last.endLine() + 1)) {
      found.add(first);
    }
  }

  /** The doc comment lines of the file in source order. */
  private static List<Span> docs(final SyntaxNode root, final SourceUnit unit) {
    final String text = unit.text();
    return walk(root)
        .filter(node -> "comment".equals(node.kind()))
        .map(SyntaxNode::span)
        .filter(span -> isDoc(text.substring(span.startOffset(), span.endOffset())))
        .sorted(java.util.Comparator.comparingInt(Span::startOffset))
        .toList();
  }

  private static boolean isDoc(final String comment) {
    return comment.startsWith(DOC) && !comment.startsWith(NOT_DOC);
  }
}
