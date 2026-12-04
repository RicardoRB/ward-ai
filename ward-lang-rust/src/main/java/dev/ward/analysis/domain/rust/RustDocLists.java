package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.List;

/**
 * The documentation lints about a paragraph that continues inside a list item or a quote: the line
 * may lack the indentation or the {@code >} marker (a lazy continuation), or be indented more than
 * the item's text (overindented). The lines are read the way CommonMark reads them, for the shapes
 * rustdoc documentation uses.
 */
final class RustDocLists {
  private RustDocLists() {}

  /** What a scan found on one line. */
  record Issue(boolean overindented, Span span) {}

  /** A list item or quote that a line is nested in. */
  record Container(boolean quote, int contentColumn, int indent) {}

  /** A continuation line that lacks the indentation or the marker of its list item or quote. */
  static List<Span> lazy(final List<RustDocMarkdown.Row> rows) {
    return RustDocListScan.run(rows).stream()
        .filter(issue -> !issue.overindented())
        .map(Issue::span)
        .toList();
  }

  /** A continuation line that is indented more than the text of its list item. */
  static List<Span> overindented(final List<RustDocMarkdown.Row> rows) {
    return RustDocListScan.run(rows).stream().filter(Issue::overindented).map(Issue::span).toList();
  }

  static int minimumIndent(final List<RustDocMarkdown.Row> rows) {
    return rows.stream()
        .filter(row -> !row.line().text().isBlank())
        .mapToInt(row -> indent(row.line().text()))
        .min()
        .orElse(0);
  }

  static int indent(final String text) {
    int count = 0;
    while (count < text.length() && (text.charAt(count) == ' ' || text.charAt(count) == '\t')) {
      count++;
    }
    return count;
  }
}
