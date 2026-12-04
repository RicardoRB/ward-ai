package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The paragraphs of a documentation block that are plain text: not a list item, a heading, a table,
 * a quote, an HTML block, a footnote definition or code. A paragraph that a list or a code block
 * follows introduces it and may end without a full stop. A quote is left unread.
 */
final class RustDocParagraphs {
  private static final String TERMINAL = ".?!…:";
  private static final Pattern HEADING = Pattern.compile("^ {0,3}#{1,6}(\\s|$)");
  private static final Pattern MARKER = Pattern.compile("^( *)([-+*]|(\\d{1,9})[.)])( +|$)");
  private static final Pattern QUOTE = Pattern.compile("^ {0,3}>");
  private static final Pattern HTML = Pattern.compile("^ {0,3}</?[A-Za-z!?]");
  private static final Pattern DEFINITION = Pattern.compile("^ {0,3}\\[\\^[^\\]]+\\]:");
  private static final Pattern RULE = Pattern.compile("^ {0,3}([-*_=])( *\\1){2,} *$");
  private static final Pattern DELIMITER =
      Pattern.compile("^\\s*\\|?\\s*:?-+:?\\s*(\\|\\s*:?-+:?\\s*)*\\|?\\s*$");
  private static final Pattern TRAILING_HTML = Pattern.compile("</?[A-Za-z][^<>]*>$");
  private static final Pattern TRAILING_IMAGE = Pattern.compile("!\\[[^\\]]*\\]\\([^)]*\\)$");
  private static final Pattern TRAILING_LINK = Pattern.compile("\\]\\([^)]*\\)$|`$|\\]$");
  private static final Pattern SYMBOLS =
      Pattern.compile("[\\u2600-\\u27BF\\uFE00-\\uFE0F\\s]+$|[\\x{1F300}-\\x{1FAFF}]+$");
  private static final String PIPE = "|";
  private static final int CODE_INDENT = 4;

  private RustDocParagraphs() {}

  /** What a block is made of, in order. */
  private enum Part {
    PARAGRAPH,
    LIST,
    CODE,
    OTHER
  }

  /** A part of the block and, for a paragraph, the place its text ends. */
  private static final Pattern REFDEF = Pattern.compile("^ {0,3}\\[[^\\]]+\\]:\\s*\\S");

  private record Element(Part part, Span end) {}

  /** The end of each paragraph that stops without a full stop or another terminal mark. */
  static List<Span> missingPunctuation(final List<RustDocMarkdown.Row> rows) {
    final List<Element> elements = elements(rows);
    final List<Span> found = new ArrayList<>();
    for (int at = 0; at < elements.size(); at++) {
      final Element element = elements.get(at);
      final boolean introduces = at + 1 < elements.size()
          && (elements.get(at + 1).part() == Part.LIST || elements.get(at + 1).part() == Part.CODE);
      if (element.part() == Part.PARAGRAPH && element.end() != null && !introduces) {
        found.add(element.end());
      }
    }
    return found;
  }

  private static List<Element> elements(final List<RustDocMarkdown.Row> rows) {
    final List<Element> elements = new ArrayList<>();
    final List<RustDocMarkdown.Row> paragraph = new ArrayList<>();
    int listColumn = -1;
    boolean afterBlank = false;
    final int min = minimumIndent(rows);
    for (int at = 0; at < rows.size(); at++) {
      final RustDocMarkdown.Row row = rows.get(at);
      if (row.code() || row.blank()) {
        close(paragraph, elements);
        add(elements, row.code() ? Part.CODE : null);
        listColumn = row.code() ? -1 : listColumn;
        afterBlank = row.blank();
        continue;
      }
      final String text = row.text();
      final int indent = indent(text);
      final boolean inList = listColumn >= 0 && (indent >= listColumn || !afterBlank);
      listColumn = inList ? listColumn : -1;
      afterBlank = false;
      final Matcher marker = MARKER.matcher(text);
      if (inList && !(marker.find() && indent < listColumn)) {
        continue;
      }
      if (marker.reset().find() && (paragraph.isEmpty() || startsList(marker))) {
        close(paragraph, elements);
        add(elements, Part.LIST);
        listColumn = indent + 1;
        continue;
      }
      if (paragraph.isEmpty() && indent - min >= CODE_INDENT) {
        add(elements, Part.CODE);
        continue;
      }
      if (!plain(rows, at) || paragraph.isEmpty() && REFDEF.matcher(text).find()) {
        close(paragraph, elements);
        add(elements, Part.OTHER);
        continue;
      }
      paragraph.add(row);
    }
    close(paragraph, elements);
    return elements;
  }

  /** The indent that the block's text shares, which rustdoc removes before reading Markdown. */
  private static int minimumIndent(final List<RustDocMarkdown.Row> rows) {
    return rows.stream()
        .filter(row -> !row.code() && !row.blank())
        .mapToInt(row -> indent(row.line().text()))
        .min()
        .orElse(0);
  }

  private static void add(final List<Element> elements, final Part part) {
    final boolean repeated = !elements.isEmpty() && elements.get(
        elements.size() - 1
    ).part() == part;
    if (part != null && !repeated) {
      elements.add(new Element(part, null));
    }
  }

  private static void close(final List<RustDocMarkdown.Row> paragraph, final List<Element> out) {
    if (!paragraph.isEmpty()) {
      out.add(new Element(Part.PARAGRAPH, end(paragraph.get(paragraph.size() - 1))));
      paragraph.clear();
    }
  }

  private static boolean startsList(final Matcher marker) {
    final String number = marker.group(3);
    return number == null || "1".equals(number);
  }

  private static boolean plain(final List<RustDocMarkdown.Row> rows, final int at) {
    final String text = rows.get(at).text();
    if (HEADING.matcher(text).find() || HTML.matcher(text).find() || QUOTE.matcher(text).find()
        || DEFINITION.matcher(text).find() || RULE.matcher(text).matches()) {
      return false;
    }
    return !tableHeader(rows, at) && !tableRow(rows, at);
  }

  private static boolean tableHeader(final List<RustDocMarkdown.Row> rows, final int at) {
    return rows.get(at).text().contains(PIPE) && at + 1 < rows.size()
        && !rows.get(at + 1).code() && rows.get(at + 1).text().contains(PIPE)
        && DELIMITER.matcher(rows.get(at + 1).text()).matches();
  }

  private static boolean tableRow(final List<RustDocMarkdown.Row> rows, final int at) {
    for (int back = at - 1; back >= 0; back--) {
      final RustDocMarkdown.Row row = rows.get(back);
      if (row.code() || row.blank()) {
        return false;
      }
      if (row.text().contains(PIPE) && DELIMITER.matcher(row.text()).matches()) {
        return true;
      }
    }
    return false;
  }

  /** The place after the last character of the paragraph's last line, or null when it is fine. */
  private static Span end(final RustDocMarkdown.Row last) {
    final String text = SYMBOLS.matcher(last.line().text()).replaceAll("");
    return terminated(text) ? null : last.line().span(text.length(), 0);
  }

  private static boolean terminated(final String text) {
    if (text.isEmpty() || TRAILING_HTML.matcher(text).find()
        || TRAILING_IMAGE.matcher(text).find()) {
      return true;
    }
    final String bare = text.replaceAll("[*_~]+$", "");
    final char last = bare.isEmpty() ? ' ' : bare.charAt(bare.length() - 1);
    if (TERMINAL.indexOf(last) >= 0) {
      return true;
    }
    return !TRAILING_LINK.matcher(bare).find() && (last == ')' || last == '"')
        && bare.length() > 1 && TERMINAL.indexOf(bare.charAt(bare.length() - 2)) >= 0;
  }

  private static int indent(final String text) {
    int count = 0;
    while (count < text.length() && text.charAt(count) == ' ') {
      count++;
    }
    return count;
  }
}
