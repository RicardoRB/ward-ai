package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/** The outer documentation and the attributes that one item carries. */
final class RustItemDocs {
  private static final String OUTER = "outerAttribute";
  private static final String COMMENT = "comment";
  private static final String HIDDEN = "#[doc(hidden)]";
  private static final String DOC_VALUE = "#[doc=";

  private RustItemDocs() {}

  /**
   * The documentation of an item.
   *
   * @param lines the lines of the {@code ///} and {@code /** *}{@code /} comments before the item
   * @param attributes the text of the outer attributes of the item, without spaces
   */
  record Docs(List<RustDocBlocks.Line> lines, List<String> attributes) {
    /** Copies the lists. */
    Docs {
      lines = List.copyOf(lines);
      attributes = List.copyOf(attributes);
    }

    /** Whether the item has documentation, in comments or in {@code #[doc = "..."]}. */
    boolean written() {
      return !lines.isEmpty() || attributes.stream().anyMatch(text -> text.startsWith(DOC_VALUE));
    }

    /** Whether the item is {@code #[doc(hidden)]}. */
    boolean hidden() {
      return attributes.contains(HIDDEN);
    }

    /** Whether an attribute of the item starts with {@code prefix}. */
    boolean has(final String prefix) {
      return attributes.stream().anyMatch(text -> text.startsWith(prefix));
    }

    /** The documentation as Markdown rows, with code blocks marked. */
    List<RustDocMarkdown.Row> rows() {
      return RustDocMarkdown.rows(new RustDocBlocks.Block(lines, false, null, false));
    }
  }

  /** The documentation of {@code holder}, a child of {@code parent}. */
  static Docs of(final SyntaxNode parent, final SyntaxNode holder) {
    List<RustDocBlocks.Line> lines = new ArrayList<>();
    List<String> attributes = new ArrayList<>();
    for (final SyntaxNode child : parent.children()) {
      if (child == holder) {
        for (final SyntaxNode own : RustTrees.children(holder, OUTER)) {
          attributes.add(RustTrees.text(own));
        }
        return new Docs(lines, attributes);
      }
      if (COMMENT.equals(child.kind())) {
        if (Boolean.FALSE.equals(RustDocBlocks.docStyle(child.fields().getOrDefault("text", "")))) {
          lines.addAll(RustDocBlocks.lines(child));
        }
      } else if (OUTER.equals(child.kind())) {
        attributes.add(RustTrees.text(child));
      } else {
        lines = new ArrayList<>();
        attributes = new ArrayList<>();
      }
    }
    return new Docs(List.of(), List.of());
  }
}
