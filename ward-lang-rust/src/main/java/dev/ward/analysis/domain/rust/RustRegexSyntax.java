package dev.ward.analysis.domain.rust;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Decides whether a pattern is certainly rejected by the syntax of the Rust {@code regex} crate. It
 * knows only the errors that the pattern text alone shows: unbalanced groups and classes, a
 * repetition with nothing to repeat, a repetition range whose bounds are reversed, a reversed
 * class range, an escape the crate does not define, a back-reference, and (unless the crate in use
 * supports them) look-around. A pattern that uses the verbose flag is not read, and any construct
 * not listed here counts as valid.
 */
final class RustRegexSyntax {
  private static final int LOOK_AHEAD_HEAD = 3;
  private static final int LOOK_BEHIND_HEAD = 4;
  private static final String QUANTIFIERS = "*+?";
  private static final Pattern VERBOSE = Pattern.compile("\\(\\?[a-zA-Z]*x");
  private static final Pattern FLAGS_ONLY = Pattern.compile("\\(\\?[a-zA-Z-]*\\)");
  private static final Pattern GROUP_HEAD =
      Pattern.compile("\\(\\?(?:P?<[A-Za-z_][A-Za-z0-9_]*>|[a-zA-Z-]*:)");
  private static final Pattern LOOKAROUND = Pattern.compile("\\(\\?(?:[=!]|<[=!])");
  private static final Pattern NAMED_REFERENCE = Pattern.compile("\\(\\?P=");
  private static final Pattern REPEAT = Pattern.compile("\\{(\\d+)(?:,(\\d*))?}");
  private static final Pattern POSIX = Pattern.compile("\\[:\\^?[a-z]+:]");

  private final String text;
  private final boolean strict;
  private int at;
  private int groups;
  private boolean atom;
  private boolean quantified;

  private RustRegexSyntax(final String text, final boolean strict) {
    this.text = text;
    this.strict = strict;
  }

  /**
   * Whether {@code pattern} is certainly invalid. {@code strict} is false when the file uses a
   * regex crate that supports look-around, back-references and more escapes.
   */
  static boolean invalid(final String pattern, final boolean strict) {
    if (VERBOSE.matcher(pattern).find()) {
      return false;
    }
    return new RustRegexSyntax(pattern, strict).broken();
  }

  private boolean broken() {
    while (at < text.length()) {
      if (step()) {
        return true;
      }
    }
    return groups != 0;
  }

  private boolean step() {
    final char c = text.charAt(at);
    return switch (c) {
      case '\\' -> escape();
      case '[' -> charClass();
      case '(' -> open();
      case ')' -> close();
      case '|' -> advance(1, false, false);
      case '{' -> repetition();
      default -> QUANTIFIERS.indexOf(c) >= 0 ? quantifier() : advance(1, true, false);
    };
  }

  private boolean advance(final int width, final boolean isAtom, final boolean isQuantifier) {
    at += width;
    atom = isAtom;
    quantified = isQuantifier;
    return false;
  }

  private boolean escape() {
    final int end = RustRegexTokens.end(text, at, strict);
    return end < 0 || advance(end - at, true, false);
  }

  private boolean open() {
    final String rest = text.substring(at);
    if (NAMED_REFERENCE.matcher(rest).lookingAt()) {
      final int end = rest.indexOf(')');
      return strict || end < 0 || advance(end + 1, true, false);
    }
    if (LOOKAROUND.matcher(rest).lookingAt()) {
      groups++;
      final boolean behind = rest.startsWith("(?<");
      return strict || advance(behind ? LOOK_BEHIND_HEAD : LOOK_AHEAD_HEAD, false, false);
    }
    final Matcher flags = FLAGS_ONLY.matcher(rest);
    if (flags.lookingAt()) {
      return advance(flags.end(), false, false);
    }
    final Matcher head = GROUP_HEAD.matcher(rest);
    groups++;
    return advance(head.lookingAt() ? head.end() : 1, false, false);
  }

  private boolean close() {
    if (groups == 0) {
      return true;
    }
    groups--;
    return advance(1, true, false);
  }

  private boolean quantifier() {
    if (!atom && !quantified) {
      return true;
    }
    final boolean lazy = text.charAt(at) == '?' && quantified;
    return advance(1, true, !lazy);
  }

  private boolean repetition() {
    final Matcher range = REPEAT.matcher(text).region(at, text.length());
    if (!range.lookingAt()) {
      return advance(1, true, false);
    }
    final boolean empty = !atom && !quantified;
    if (empty || RustRegexTokens.reversed(range.group(1), range.group(2))) {
      return true;
    }
    return advance(range.end() - range.start(), true, true);
  }

  private boolean charClass() {
    final Matcher posix = POSIX.matcher(text).region(at, text.length());
    if (posix.lookingAt()) {
      return advance(posix.end() - posix.start(), true, false);
    }
    final int end = RustRegexClass.scan(text, at, strict);
    return end < 0 || advance(end - at, true, false);
  }
}
