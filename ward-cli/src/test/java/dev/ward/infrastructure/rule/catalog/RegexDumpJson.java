package dev.ward.infrastructure.rule.catalog;

import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Writes one dump line: a pattern with every text set and the matches Java finds in each. */
final class RegexDumpJson {
  private static final int MAX_MATCHES = 100;
  private static final int FIRST_PRINTABLE = ' ';

  private RegexDumpJson() {}

  /** Returns the JSON line (with its newline) of {@code pattern} over {@code texts}. */
  static String line(
      final String id,
      final String key,
      final String source,
      final Pattern pattern,
      final List<String> texts
  ) {
    final StringBuilder out = new StringBuilder();
    out.append("{\"rule\":").append(quote(id)).append(",\"key\":").append(quote(key))
        .append(",\"pattern\":").append(quote(source)).append(",\"texts\":[");
    boolean first = true;
    for (int set = 0; set < RegexTextSets.COUNT; set++) {
      for (final String text : texts) {
        out.append(first ? "" : ",").append(
            positions(pattern, RegexTextSets.variant(text, set), set)
        );
        first = false;
      }
    }
    return out.append("]}\n").toString();
  }

  /** One text with its find() spans and full-match flag, in code point indices. */
  private static String positions(final Pattern pattern, final String text, final int set) {
    final StringBuilder spans = new StringBuilder();
    final Matcher matcher = pattern.matcher(text);
    int count = 0;
    while (count < MAX_MATCHES && matcher.find()) {
      spans.append(count == 0 ? "" : ",").append('[')
          .append(text.codePointCount(0, matcher.start())).append(',')
          .append(text.codePointCount(0, matcher.end())).append(']');
      count++;
    }
    return "{\"t\":" + quote(text) + ",\"find\":[" + spans + "],\"full\":"
        + pattern.matcher(text).matches() + ",\"set\":" + set + "}";
  }

  private static String quote(final String text) {
    final StringBuilder out = new StringBuilder("\"");
    text.codePoints().forEach(cp -> appendEscaped(out, cp));
    return out.append('"').toString();
  }

  private static void appendEscaped(final StringBuilder out, final int cp) {
    switch (cp) {
      case '"' -> out.append("\\\"");
      case '\\' -> out.append("\\\\");
      case '\n' -> out.append("\\n");
      case '\r' -> out.append("\\r");
      case '\t' -> out.append("\\t");
      default -> {
        if (cp < FIRST_PRINTABLE || (cp >= Character.MIN_SURROGATE && cp <= Character.MAX_SURROGATE)) {
          out.append(String.format("\\u%04x", cp));
        } else {
          out.appendCodePoint(cp);
        }
      }
    }
  }
}
