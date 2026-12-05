package dev.ward.domain.config;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/**
 * A {@code partial} path pattern relative to the project root: {@code **} matches any number of
 * directories, {@code *} any characters within one name, {@code ?} one character, and {@code {a,b}}
 * either text (groups may nest).
 */
final class PathPattern {
  private static final String ANY_DEPTH = "**";
  private static final char STAR = '*';
  private static final char ANY = '?';
  private static final char OPEN = '{';
  private static final char CLOSE = '}';
  private static final String SEPARATOR = "/";

  private final List<List<String>> alternatives;

  private PathPattern(final List<List<String>> alternatives) {
    this.alternatives = alternatives;
  }

  static PathPattern of(final String pattern) {
    return new PathPattern(
        expand(pattern.replace('\\', '/')).stream()
            .map(text -> List.of(text.split(SEPARATOR, -1)))
            .toList()
    );
  }

  /** Returns whether {@code path}, root-relative with {@code /} separators, matches. */
  boolean matches(final String path) {
    final List<String> names = List.of(path.split(SEPARATOR, -1));
    return alternatives.stream().anyMatch(segments -> matches(segments, 0, names, 0));
  }

  /** Expands the first brace group into one pattern per alternative, recursively. */
  private static List<String> expand(final String pattern) {
    final int open = pattern.indexOf(OPEN);
    final int close = open < 0 ? -1 : closing(pattern, open);
    if (close < 0) {
      return List.of(pattern);
    }
    final List<String> expanded = new ArrayList<>();
    for (final String option : options(pattern.substring(open + 1, close))) {
      expanded.addAll(expand(pattern.substring(0, open) + option + pattern.substring(close + 1)));
    }
    return expanded;
  }

  /** The index of the brace that closes the one at {@code open}, or -1 when it is unbalanced. */
  private static int closing(final String pattern, final int open) {
    int depth = 0;
    for (int index = open; index < pattern.length(); index++) {
      depth += pattern.charAt(index) == OPEN ? 1 : 0;
      depth -= pattern.charAt(index) == CLOSE ? 1 : 0;
      if (depth == 0) {
        return index;
      }
    }
    return -1;
  }

  /** Splits a group body at its top-level commas. */
  private static List<String> options(final String body) {
    final List<String> options = new ArrayList<>();
    int depth = 0;
    int start = 0;
    for (int index = 0; index < body.length(); index++) {
      final char character = body.charAt(index);
      depth += character == OPEN ? 1 : 0;
      depth -= character == CLOSE ? 1 : 0;
      if (character == ',' && depth == 0) {
        options.add(body.substring(start, index));
        start = index + 1;
      }
    }
    options.add(body.substring(start));
    return options;
  }

  private boolean matches(
      final List<String> segments,
      final int segment,
      final List<String> names,
      final int name
  ) {
    if (segment == segments.size()) {
      return name == names.size();
    }
    final String current = segments.get(segment);
    if (ANY_DEPTH.equals(current)) {
      return matches(segments, segment + 1, names, name)
          || name < names.size() && matches(segments, segment, names, name + 1);
    }
    return name < names.size()
        && Pattern.matches(regex(current), names.get(name))
        && matches(segments, segment + 1, names, name + 1);
  }

  private static String regex(final String segment) {
    final StringBuilder regex = new StringBuilder(segment.length() * 2);
    for (int index = 0; index < segment.length(); index++) {
      final char character = segment.charAt(index);
      regex.append(
          switch (character) {
            case STAR -> "[^/]*";
            case ANY -> "[^/]";
            default -> Pattern.quote(String.valueOf(character));
          }
      );
    }
    return regex.toString();
  }
}
