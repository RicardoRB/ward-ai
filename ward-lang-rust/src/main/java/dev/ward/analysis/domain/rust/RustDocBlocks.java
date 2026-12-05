package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/**
 * The documentation of a Rust file as Markdown lines. The tree has one comment node per {@code ///}
 * line or {@code /** *}{@code /} block; a run of them (plain comments between them do not split it)
 * is the documentation that one item, or one module for {@code //!}, carries.
 */
final class RustDocBlocks {
  static final String HIDDEN = "#[doc(hidden)]";
  static final int MARKER = 3;
  private static final String TEXT = "text";
  private static final String COMMENT = "comment";
  private static final String OUTER_ATTRIBUTE = "outerAttribute";
  private static final String LINE_DOC = "///";
  private static final String LINE_INNER = "//!";
  private static final String BLOCK_DOC = "/**";
  private static final String BLOCK_INNER = "/*!";

  private RustDocBlocks() {}

  /**
   * One line of documentation.
   *
   * @param text the line without its comment mark, with the space after the mark kept
   * @param line the 1-based source line
   * @param column the 1-based column of the first character of {@code text}
   * @param offset the character offset of the first character of {@code text}
   */
  record Line(String text, int line, int column, int offset) {
    /** The span of {@code length} characters of the line from {@code from}. */
    Span span(final int from, final int length) {
      return new Span(
          line,
          column + from,
          line,
          column + from + Math.max(length, 1),
          offset + from,
          offset + from + Math.max(length, 1)
      );
    }
  }

  /**
   * The documentation of one item.
   *
   * @param lines the lines in source order
   * @param inner whether the block is {@code //!} documentation
   * @param node the first comment node
   * @param hidden whether the item that follows is {@code #[doc(hidden)]}
   */
  record Block(List<Line> lines, boolean inner, SyntaxNode node, boolean hidden) {
    /** Copies the lines. */
    Block {
      lines = List.copyOf(lines);
    }
  }

  /** Every documentation block below {@code root}, in source order. */
  static List<Block> of(final SyntaxNode root) {
    final List<Block> blocks = new ArrayList<>();
    collect(root, blocks);
    return blocks;
  }

  static void collect(final SyntaxNode node, final List<Block> blocks) {
    final RustDocRun run = new RustDocRun(blocks);
    for (final SyntaxNode child : node.children()) {
      if (OUTER_ATTRIBUTE.equals(child.kind())) {
        run.attribute(child);
      } else if (COMMENT.equals(child.kind())) {
        run.comment(child);
      } else {
        run.other(child);
      }
    }
    run.finish();
  }

  static boolean hidden(final SyntaxNode item) {
    return item.children().stream()
        .takeWhile(child -> !COMMENT.equals(child.kind()))
        .anyMatch(child -> OUTER_ATTRIBUTE.equals(child.kind()) && HIDDEN.equals(text(child)));
  }

  static String text(final SyntaxNode node) {
    if (node.children().isEmpty()) {
      return node.fields().getOrDefault(TEXT, "");
    }
    final StringBuilder out = new StringBuilder();
    node.children().forEach(child -> out.append(text(child)));
    return out.toString();
  }

  /** Whether the comment is documentation: false for outer, true for inner, null for neither. */
  static Boolean docStyle(final String text) {
    if (text.startsWith("////") || text.startsWith("/***") || "/**/".equals(text)) {
      return null;
    }
    if (text.startsWith(LINE_DOC) || text.startsWith(BLOCK_DOC)) {
      return Boolean.FALSE;
    }
    return text.startsWith(LINE_INNER) || text.startsWith(BLOCK_INNER) ? Boolean.TRUE : null;
  }

  static Block block(final List<SyntaxNode> comments, final boolean inner, final boolean hidden) {
    final List<Line> lines = new ArrayList<>();
    for (final SyntaxNode comment : comments) {
      lines.addAll(lines(comment));
    }
    return new Block(lines, inner, comments.get(0), hidden);
  }

  /** The lines of one documentation comment. */
  static List<Line> lines(final SyntaxNode comment) {
    final String text = comment.fields().getOrDefault(TEXT, "");
    final Span span = comment.span();
    if (text.startsWith(LINE_DOC) || text.startsWith(LINE_INNER)) {
      return List.of(
          new Line(
              text.substring(MARKER),
              span.startLine(),
              span.startColumn() + MARKER,
              span.startOffset() + MARKER
          )
      );
    }
    return RustDocBlockComments.lines(text, span);
  }
}
