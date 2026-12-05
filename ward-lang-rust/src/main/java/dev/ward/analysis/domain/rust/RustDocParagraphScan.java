package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** One pass over the rows of a documentation block that splits them into its parts. */
final class RustDocParagraphScan {
  private static final Pattern MARKER = Pattern.compile("^( *)([-+*]|(\\d{1,9})[.)])( +|$)");
  private static final Pattern REFDEF = Pattern.compile("^ {0,3}\\[[^\\]]+\\]:\\s*\\S");
  private static final int CODE_INDENT = 4;
  private static final int NO_LIST = -1;

  private final List<RustDocMarkdown.Row> rows;
  private final int min;
  private final List<RustDocParagraphs.Element> elements = new ArrayList<>();
  private final List<RustDocMarkdown.Row> paragraph = new ArrayList<>();
  private int listColumn = NO_LIST;
  private boolean afterBlank;

  private RustDocParagraphScan(final List<RustDocMarkdown.Row> rows) {
    this.rows = List.copyOf(rows);
    this.min = minimumIndent(rows);
  }

  /** The parts of the block, in order, with the end of each paragraph. */
  static List<RustDocParagraphs.Element> run(final List<RustDocMarkdown.Row> rows) {
    final RustDocParagraphScan scan = new RustDocParagraphScan(rows);
    for (int at = 0; at < rows.size(); at++) {
      scan.step(at);
    }
    scan.close();
    return scan.elements;
  }

  private void step(final int at) {
    final RustDocMarkdown.Row row = rows.get(at);
    if (row.code() || row.blank()) {
      separator(row);
    } else {
      content(row, at);
    }
  }

  private void separator(final RustDocMarkdown.Row row) {
    close();
    add(row.code() ? RustDocParagraphs.Part.CODE : null);
    listColumn = row.code() ? NO_LIST : listColumn;
    afterBlank = row.blank();
  }

  private void content(final RustDocMarkdown.Row row, final int at) {
    final String text = row.text();
    final int indent = RustDocParagraphs.indent(text);
    final Matcher marker = MARKER.matcher(text);
    if (insideList(marker, indent) || startsListItem(marker, indent)) {
      return;
    }
    paragraphLine(row, at, text, indent);
  }

  /** Whether the line continues the open list item without starting a sibling or leaving it. */
  private boolean insideList(final Matcher marker, final int indent) {
    final boolean inList = listColumn >= 0 && (indent >= listColumn || !afterBlank);
    listColumn = inList ? listColumn : NO_LIST;
    afterBlank = false;
    return inList && !(marker.find() && indent < listColumn);
  }

  private void paragraphLine(
      final RustDocMarkdown.Row row,
      final int at,
      final String text,
      final int indent
  ) {
    if (paragraph.isEmpty() && indent - min >= CODE_INDENT) {
      add(RustDocParagraphs.Part.CODE);
    } else if (!RustDocParagraphs.plain(rows, at)
        || paragraph.isEmpty() && REFDEF.matcher(text).find()) {
      close();
      add(RustDocParagraphs.Part.OTHER);
    } else {
      paragraph.add(row);
    }
  }

  private boolean startsListItem(final Matcher marker, final int indent) {
    if (marker.reset().find() && (paragraph.isEmpty() || RustDocParagraphs.startsList(marker))) {
      close();
      add(RustDocParagraphs.Part.LIST);
      listColumn = indent + 1;
      return true;
    }
    return false;
  }

  /** The indent that the block's text shares, which rustdoc removes before reading Markdown. */
  private static int minimumIndent(final List<RustDocMarkdown.Row> rows) {
    return rows.stream()
        .filter(row -> !row.code() && !row.blank())
        .mapToInt(row -> RustDocParagraphs.indent(row.line().text()))
        .min()
        .orElse(0);
  }

  private void add(final RustDocParagraphs.Part part) {
    final boolean repeated =
        !elements.isEmpty() && elements.get(elements.size() - 1).part() == part;
    if (part != null && !repeated) {
      elements.add(new RustDocParagraphs.Element(part, null));
    }
  }

  private void close() {
    if (!paragraph.isEmpty()) {
      final Span end = RustDocParagraphs.end(paragraph.get(paragraph.size() - 1));
      elements.add(new RustDocParagraphs.Element(RustDocParagraphs.Part.PARAGRAPH, end));
      paragraph.clear();
    }
  }
}
