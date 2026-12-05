package dev.ward.analysis.domain.rust;

import java.util.regex.Pattern;

/** Decides whether a word of documentation text names code: the rules behind {@link RustDocWords}. */
final class RustDocCodeWords {
  private static final Pattern URL = Pattern.compile("^[A-Za-z][A-Za-z0-9+.\\-]*://[^/?#\\s]+.*");
  private static final String COLONS = "::";
  private static final String CALL = "()";
  private static final String PAST_SUFFIX = "ified";

  private RustDocCodeWords() {}

  static boolean report(final String word) {
    if (URL.matcher(word).matches()) {
      return true;
    }
    final boolean underscore = hasUnderscore(word);
    if (underscore && word.indexOf('-') >= 0 && !"-".equals(word)) {
      return false;
    }
    return underscore || word.contains(COLONS) || camelCase(word) || word.endsWith(CALL);
  }

  private static boolean hasUnderscore(final String word) {
    return !"_".equals(word) && !word.contains("\\_") && word.indexOf('_') >= 0;
  }

  private static boolean camelCase(final String word) {
    if (word.isEmpty() || Character.isDigit(word.charAt(0)) || isAsciiLower(word.charAt(0))) {
      return false;
    }
    final String stem = stem(word);
    return stem.chars().allMatch(Character::isLetterOrDigit)
        && stem.chars().filter(Character::isUpperCase).limit(2).count() > 1
        && stem.chars().anyMatch(Character::isLowerCase);
  }

  private static String stem(final String word) {
    if (word.endsWith("es") && upper(word.substring(0, word.length() - 2))
        && lastIsSOrX(word.substring(0, word.length() - 2))) {
      return word.substring(0, word.length() - 2);
    }
    if (word.endsWith(PAST_SUFFIX)
        && upper(word.substring(0, word.length() - PAST_SUFFIX.length()))) {
      return word.substring(0, word.length() - PAST_SUFFIX.length());
    }
    return word.endsWith("s") ? word.substring(0, word.length() - 1) : word;
  }

  private static boolean upper(final String text) {
    return text.chars().allMatch(c -> c >= 'A' && c <= 'Z');
  }

  private static boolean lastIsSOrX(final String text) {
    return !text.isEmpty() && (text.endsWith("S") || text.endsWith("X"));
  }

  private static boolean isAsciiLower(final char character) {
    return character >= 'a' && character <= 'z';
  }
}
