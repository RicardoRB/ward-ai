package dev.ward.domain.suppression.node;

import java.util.ArrayList;
import java.util.List;

/**
 * Finds the comments of a JavaScript or TypeScript source, so that a directive inside a string is
 * not read as one. It knows quotes and template literals, not regular expression literals:
 * shortcut, a regular expression that holds a quote can hide a comment on its line, which only
 * loses a suppression and never invents one.
 */
final class JsComments {
  private static final char NEWLINE = '\n';
  private static final char NONE = '\0';
  private static final char TEMPLATE = '`';
  private static final int NEXT = 1;
  private static final int OPENER = 2;
  private static final String BLOCK_END = "*/";
  private static final int NOT_FOUND = -1;
  private final String text;
  private final List<JsComment> found = new ArrayList<>();
  private int pos;
  private int line = 1;

  private JsComments(final String text) {
    this.text = text;
  }

  /** Returns the comments of {@code text}, in source order. */
  static List<JsComment> of(final String text) {
    return new JsComments(text).scan();
  }

  private List<JsComment> scan() {
    while (pos < text.length()) {
      step();
    }
    return List.copyOf(found);
  }

  private void step() {
    final char current = text.charAt(pos);
    switch (current) {
      case '/' -> slash();
      case '"', '\'', TEMPLATE -> quoted(current);
      case NEWLINE -> newline();
      default -> pos++;
    }
  }

  private void newline() {
    line++;
    pos++;
  }

  private void slash() {
    switch (peek()) {
      case '/' -> lineComment();
      case '*' -> blockComment();
      default -> pos++;
    }
  }

  private char peek() {
    final int next = pos + NEXT;
    return next < text.length() ? text.charAt(next) : NONE;
  }

  private void lineComment() {
    final int start = pos + OPENER;
    final int newline = text.indexOf(NEWLINE, start);
    final int end = newline == NOT_FOUND ? text.length() : newline;
    found.add(new JsComment(text.substring(start, end), line, line));
    pos = end;
  }

  /** An unclosed block comment is a syntax error, so it holds no directive. */
  private void blockComment() {
    final int start = pos + OPENER;
    final int close = text.indexOf(BLOCK_END, start);
    final int end = close == NOT_FOUND ? text.length() : close;
    final int first = line;
    line += (int)text.substring(start, end).chars().filter(c -> c == NEWLINE).count();
    if (close != NOT_FOUND) {
      found.add(new JsComment(text.substring(start, end), first, line));
    }
    pos = close == NOT_FOUND ? text.length() : close + OPENER;
  }

  private void quoted(final char quote) {
    pos++;
    while (pos < text.length()) {
      final char current = text.charAt(pos);
      if (current == quote) {
        pos++;
        return;
      }
      if (current == NEWLINE && quote != TEMPLATE) {
        return;
      }
      inString(current);
    }
  }

  private void inString(final char current) {
    switch (current) {
      case '\\' -> escape();
      case NEWLINE -> newline();
      default -> pos++;
    }
  }

  private void escape() {
    pos++;
    if (pos < text.length()) {
      line += text.charAt(pos) == NEWLINE ? NEXT : 0;
      pos++;
    }
  }
}
