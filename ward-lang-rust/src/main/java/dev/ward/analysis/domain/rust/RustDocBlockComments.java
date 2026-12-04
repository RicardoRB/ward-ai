package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The lines of a {@code /** *}{@code /} documentation block comment. */
final class RustDocBlockComments {
  private static final String BLOCK_END = "*/";
  private static final Pattern NEWLINE = Pattern.compile("\r\n|\n|\r");
  private static final Pattern BLOCK_PREFIX = Pattern.compile("^\\s*\\*(?!/)");

  private RustDocBlockComments() {}

  static List<RustDocBlocks.Line> lines(final String text, final Span span) {
    final String body = text.endsWith(BLOCK_END)
        ? text.substring(0, text.length() - BLOCK_END.length())
        : text;
    final List<RustDocBlocks.Line> lines = new ArrayList<>();
    int start = 0;
    int number = span.startLine();
    final Matcher matcher = NEWLINE.matcher(body);
    while (start <= body.length()) {
      final int end = matcher.find(start) ? matcher.start() : body.length();
      final String raw = body.substring(start, end);
      lines.add(blockLine(raw, start, number, span, start == 0));
      if (end >= body.length()) {
        break;
      }
      start = matcher.end();
      number++;
    }
    return lines;
  }

  private static RustDocBlocks.Line blockLine(
      final String raw,
      final int start,
      final int number,
      final Span span,
      final boolean first
  ) {
    final int skip = first ? RustDocBlocks.MARKER : prefix(raw);
    final int column = first ? span.startColumn() + RustDocBlocks.MARKER : 1 + skip;
    return new RustDocBlocks.Line(
        raw.substring(skip),
        number,
        column,
        span.startOffset() + start + skip
    );
  }

  private static int prefix(final String raw) {
    final Matcher matcher = BLOCK_PREFIX.matcher(raw);
    return matcher.find() ? matcher.end() : 0;
  }
}
