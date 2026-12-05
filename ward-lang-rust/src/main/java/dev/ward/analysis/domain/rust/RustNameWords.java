package dev.ward.analysis.domain.rust;

import java.util.ArrayList;
import java.util.List;

/** The words of a camel-case name, and what two word lists share. */
final class RustNameWords {
  private RustNameWords() {}

  static List<String> camelWords(final String name) {
    final List<String> words = new ArrayList<>();
    int start = 0;
    for (int at = 1; at < name.length(); at++) {
      final char current = name.charAt(at);
      final char before = name.charAt(at - 1);
      final boolean next = at + 1 < name.length() && Character.isLowerCase(name.charAt(at + 1));
      if (Character.isUpperCase(current)
          && (!Character.isUpperCase(before) || next)) {
        words.add(name.substring(start, at));
        start = at;
      }
    }
    words.add(name.substring(start));
    return words;
  }

  static int commonPrefix(final List<String> left, final List<String> right) {
    int at = 0;
    while (at < left.size() && at < right.size() && left.get(at).equals(right.get(at))) {
      at++;
    }
    return at;
  }

  static int commonSuffix(final List<String> left, final List<String> right) {
    int at = 0;
    while (at < left.size() && at < right.size()
        && left.get(left.size() - 1 - at).equals(right.get(right.size() - 1 - at))) {
      at++;
    }
    return at;
  }
}
