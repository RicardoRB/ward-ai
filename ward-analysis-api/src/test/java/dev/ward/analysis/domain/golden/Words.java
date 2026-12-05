package dev.ward.analysis.domain.golden;

import java.util.List;

/** The space-separated words of one script line, read from left to right. */
final class Words {
  private static final String SEPARATOR = " ";

  private final List<String> parts;
  private int at;

  private Words(final List<String> parts) {
    this.parts = parts;
  }

  static Words of(final String line) {
    return new Words(List.of(line.split(SEPARATOR)));
  }

  /** The last word keeps its spaces: the line is cut into at most {@code count} words. */
  static Words limited(final String line, final int count) {
    return new Words(List.of(line.split(SEPARATOR, count)));
  }

  String next() {
    final String word = parts.get(at);
    at++;
    return word;
  }

  int nextInt() {
    return Integer.parseInt(next());
  }

  boolean nextBoolean() {
    return Boolean.parseBoolean(next());
  }
}
