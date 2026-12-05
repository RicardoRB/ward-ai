package dev.ward.analysis.domain.rust;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reads the lines of a documentation block as Markdown: which lines are fenced code, and which
 * characters of the others are inline code or HTML, which the Markdown lints leave alone.
 */
final class RustDocMarkdown {
  private static final Pattern FENCE = Pattern.compile("^ {0,3}(`{3,}|~{3,})(.*)$");
  private static final Pattern HTML = Pattern.compile("</?[A-Za-z][^<>]*>");
  private static final char TICK = '`';
  private static final char BREAK = '\n';
  private static final char MASK = ' ';

  private RustDocMarkdown() {}

  /**
   * One documentation line.
   *
   * @param line the line as {@link RustDocBlocks} read it
   * @param text the text of the line with inline code and HTML tags blanked out, of the same length
   * @param code whether the line is in a fenced code block, fences included
   * @param info the text after the opening fence, or null when the line is not an opening fence
   */
  record Row(RustDocBlocks.Line line, String text, boolean code, String info) {
    /** Whether the line has no text. */
    boolean blank() {
      return !code && line.text().isBlank();
    }
  }

  /** The rows of {@code block}, with code blocks marked and inline code blanked out. */
  static List<Row> rows(final RustDocBlocks.Block block) {
    final List<Row> rows = new ArrayList<>();
    String fence = null;
    for (final RustDocBlocks.Line line : block.lines()) {
      final Matcher matcher = FENCE.matcher(line.text());
      final boolean matches = matcher.matches();
      final boolean closes = fence != null && matches && closesFence(fence, matcher);
      final boolean opens = fence == null && matches;
      final String info = opens ? matcher.group(2).strip() : null;
      final boolean code = fence != null || opens;
      rows.add(new Row(line, line.text(), code, info));
      fence = nextFence(fence, matcher, opens, closes);
    }
    return blanked(rows);
  }

  private static boolean closesFence(final String fence, final Matcher matcher) {
    return matcher.group(1).charAt(0) == fence.charAt(0)
        && matcher.group(1).length() >= fence.length()
        && matcher.group(2).isBlank();
  }

  private static String nextFence(
      final String fence,
      final Matcher matcher,
      final boolean opens,
      final boolean closes
  ) {
    if (opens) {
      return matcher.group(1);
    }
    return closes ? null : fence;
  }

  private static List<Row> blanked(final List<Row> rows) {
    final List<Row> out = new ArrayList<>(rows);
    int index = 0;
    while (index < rows.size()) {
      if (rows.get(index).code()) {
        index++;
        continue;
      }
      int end = index;
      while (end < rows.size() && !rows.get(end).code()) {
        end++;
      }
      final String[] parts = blank(joined(rows, index, end)).split("\n", -1);
      for (int at = index; at < end; at++) {
        out.set(at, withText(rows.get(at), parts[at - index]));
      }
      index = end;
    }
    return out;
  }

  private static String joined(final List<Row> rows, final int from, final int to) {
    final StringBuilder joined = new StringBuilder();
    for (final Row row : rows.subList(from, to)) {
      joined.append(row.line().text()).append(BREAK);
    }
    return joined.toString();
  }

  private static Row withText(final Row row, final String text) {
    return new Row(row.line(), text, row.code(), row.info());
  }

  /** Blanks out the inline code spans and the HTML tags of {@code text}, keeping its length. */
  static String blank(final String text) {
    final char[] chars = text.toCharArray();
    int at = 0;
    while (at < chars.length) {
      if (chars[at] != TICK || at > 0 && chars[at - 1] == '\\') {
        at++;
        continue;
      }
      int run = at;
      while (run < chars.length && chars[run] == TICK) {
        run++;
      }
      final int close = closing(chars, run, run - at);
      if (close < 0) {
        at = run;
        continue;
      }
      mask(chars, at, close);
      at = close;
    }
    final Matcher html = HTML.matcher(new String(chars));
    while (html.find()) {
      mask(chars, html.start(), html.end());
    }
    return new String(chars);
  }

  /** Masks the range but keeps the line breaks, so a span over several lines keeps its rows. */
  private static void mask(final char[] chars, final int from, final int to) {
    for (int at = from; at < to; at++) {
      if (chars[at] != BREAK) {
        chars[at] = MASK;
      }
    }
  }

  private static int closing(final char[] chars, final int from, final int width) {
    int at = from;
    while (at < chars.length) {
      if (chars[at] != TICK) {
        at++;
        continue;
      }
      int run = at;
      while (run < chars.length && chars[run] == TICK) {
        run++;
      }
      if (run - at == width) {
        return run;
      }
      at = run;
    }
    return -1;
  }
}
