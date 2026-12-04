package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The documentation lints about links, link definitions and footnotes. */
final class RustDocLinks {
  private static final Pattern BROKEN =
      Pattern.compile("(?<!\\\\)\\[[^\\[\\]]*\\]\\([^)\\s]+$");
  private static final Pattern QUOTED =
      Pattern.compile("(?<!\\\\)\\[\\s*(?:'[^\\[\\]]*'|\"[^\\[\\]]*\")\\s*\\](?!:)");
  private static final Pattern REFDEF = Pattern.compile(
      "^\\s*(?:(?:[-+*]|\\d{1,9}[.)]|>)\\s*)+(\\[(?:[^\\]\\\\]|\\\\.)+\\]:)"
  );
  private static final Pattern FOOTNOTE = Pattern.compile("(?<!\\\\)\\[\\^(\\d{1,63})\\](?!:)");
  private static final Pattern FOOTNOTE_DEFINITION = Pattern.compile("^\\s*\\[\\^(\\d+)\\]:");

  private RustDocLinks() {}

  /** A link whose destination breaks across lines, so that it is not a link. */
  static List<Span> brokenLinks(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (int at = 0; at + 1 < rows.size(); at++) {
      final RustDocMarkdown.Row row = rows.get(at);
      final Matcher matcher = BROKEN.matcher(row.text());
      if (!row.code() && !rows.get(at + 1).code() && rows.get(at + 1).text().indexOf(')') >= 0
          && matcher.find()) {
        found.add(row.line().span(matcher.start(), 1));
      }
    }
    return found;
  }

  /** A link whose text is written in quotes, which is a typo for backticks. */
  static List<Span> quotedLinks(final List<RustDocMarkdown.Row> rows) {
    return matches(rows, QUOTED, 0, 1);
  }

  /** A link reference definition at the start of a list item or a quote. */
  static List<Span> nestedDefinitions(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (int at = 0; at < rows.size(); at++) {
      final RustDocMarkdown.Row row = rows.get(at);
      final Matcher matcher = REFDEF.matcher(row.text());
      if (!row.code() && matcher.find() && !continuesQuote(rows, at, matcher.start(1))) {
        found.add(row.line().span(matcher.start(1), matcher.end(1) - matcher.start(1)));
      }
    }
    return found;
  }

  /** A footnote reference whose definition the documentation does not have. */
  static List<Span> footnotes(final List<RustDocMarkdown.Row> rows) {
    final Set<String> defined = new HashSet<>();
    for (final RustDocMarkdown.Row row : rows) {
      final Matcher matcher = FOOTNOTE_DEFINITION.matcher(row.text());
      if (!row.code() && matcher.find()) {
        defined.add(matcher.group(1));
      }
    }
    final List<Span> found = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      final Matcher matcher = FOOTNOTE.matcher(row.text());
      while (!row.code() && matcher.find()) {
        if (!defined.contains(matcher.group(1))) {
          found.add(row.line().span(matcher.start(), matcher.end() - matcher.start()));
        }
      }
    }
    return found;
  }

  /** A definition after a quote marker that follows a paragraph line is text, not a definition. */
  private static boolean continuesQuote(
      final List<RustDocMarkdown.Row> rows,
      final int at,
      final int start
  ) {
    final String text = rows.get(at).text();
    final boolean quote = text.substring(0, start).stripTrailing().endsWith(">");
    return quote && at > 0 && !rows.get(at - 1).code() && !rows.get(at - 1).text().isBlank();
  }

  private static List<Span> matches(
      final List<RustDocMarkdown.Row> rows,
      final Pattern pattern,
      final int group,
      final int shift
  ) {
    final List<Span> found = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      final Matcher matcher = pattern.matcher(row.text());
      while (!row.code() && matcher.find()) {
        final int start = matcher.start(group) + shift;
        found.add(row.line().span(start, matcher.end(group) - start));
      }
    }
    return found;
  }
}
