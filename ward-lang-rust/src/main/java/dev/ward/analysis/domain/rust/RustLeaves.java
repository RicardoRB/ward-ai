package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.stream.Stream;

/** The tokens under a syntax node, which the checks that count the uses of a name read. */
final class RustLeaves {
  private static final String COMMENT = "comment";
  private static final String TEXT = "text";
  private static final String RAW_PREFIX = "r#";

  private RustLeaves() {}

  /** The tokens of {@code node} in source order; a comment is not one. */
  static Stream<SyntaxNode> of(final SyntaxNode node) {
    if (node.children().isEmpty()) {
      return COMMENT.equals(node.kind()) ? Stream.empty() : Stream.of(node);
    }
    return node.children().stream().flatMap(RustLeaves::of);
  }

  /** The text of a token, without the {@code r#} of a raw identifier. */
  static String text(final SyntaxNode leaf) {
    final String text = leaf.fields().getOrDefault(TEXT, "");
    return text.startsWith(RAW_PREFIX) ? text.substring(RAW_PREFIX.length()) : text;
  }

  /** The tokens of {@code scope} that spell {@code name}, except the one at {@code skipOffset}. */
  static List<SyntaxNode> uses(final SyntaxNode scope, final String name, final int skipOffset) {
    return of(scope)
        .filter(leaf -> name.equals(text(leaf)) && leaf.span().startOffset() != skipOffset)
        .toList();
  }

  /** The first token of {@code node} whose text starts with {@code prefix}. */
  static Optional<SyntaxNode> first(final SyntaxNode node, final String prefix) {
    return of(node).filter(leaf -> text(leaf).startsWith(prefix)).findFirst();
  }

  /** The nodes from {@code from} down to {@code target}, both included; empty when not below. */
  static List<SyntaxNode> path(final SyntaxNode from, final SyntaxNode target) {
    if (from == target) {
      return List.of(from);
    }
    for (final SyntaxNode child : from.children()) {
      final List<SyntaxNode> below = path(child, target);
      if (!below.isEmpty()) {
        return Stream.concat(Stream.of(from), below.stream()).toList();
      }
    }
    return List.of();
  }
}
