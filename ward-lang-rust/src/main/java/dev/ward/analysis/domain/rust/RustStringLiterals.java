package dev.ward.analysis.domain.rust;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Reads the value of a Rust string literal from its source text. */
final class RustStringLiterals {
  private static final Pattern RAW = Pattern.compile("^r(#*)\"(.*)\"\\1$", Pattern.DOTALL);
  private static final Pattern CONTINUATION = Pattern.compile("^\\r?\\n\\s*");
  private static final Pattern HEX = Pattern.compile("^x([0-7][0-9a-fA-F])");
  private static final Pattern UNICODE = Pattern.compile("^u\\{([0-9a-fA-F]{1,6})}");
  private static final String SIMPLE = "nrt\\0'\"";
  private static final String SIMPLE_VALUES = "\n\r\t\\\0'\"";
  private static final int HEX_RADIX = 16;
  private static final char BACKSLASH = '\\';

  private RustStringLiterals() {}

  /** The value of the literal {@code source}, or null when it is not a plain or raw string. */
  static String value(final String source) {
    final Matcher raw = RAW.matcher(source);
    if (raw.matches()) {
      return raw.group(2);
    }
    if (source.length() < 2 || source.charAt(0) != '"' || !source.endsWith("\"")) {
      return null;
    }
    return unescape(source.substring(1, source.length() - 1));
  }

  private static String unescape(final String body) {
    final StringBuilder out = new StringBuilder();
    int at = 0;
    while (at < body.length()) {
      final char c = body.charAt(at);
      if (c != BACKSLASH) {
        out.append(c);
        at++;
        continue;
      }
      final String rest = body.substring(at + 1);
      final int used = escape(rest, out);
      if (used < 0) {
        return null;
      }
      at += 1 + used;
    }
    return out.toString();
  }

  /** Appends the character that the escape at the start of {@code rest} stands for. */
  private static int escape(final String rest, final StringBuilder out) {
    if (rest.isEmpty()) {
      return -1;
    }
    final int simple = SIMPLE.indexOf(rest.charAt(0));
    if (simple >= 0) {
      out.append(SIMPLE_VALUES.charAt(simple));
      return 1;
    }
    final Matcher continuation = CONTINUATION.matcher(rest);
    if (continuation.find()) {
      return continuation.end();
    }
    return numeric(rest, out);
  }

  private static int numeric(final String rest, final StringBuilder out) {
    final Matcher hex = HEX.matcher(rest);
    if (hex.find()) {
      out.append((char) Integer.parseInt(hex.group(1), HEX_RADIX));
      return hex.end();
    }
    final Matcher unicode = UNICODE.matcher(rest);
    if (unicode.find()) {
      final int point = Integer.parseInt(unicode.group(1), HEX_RADIX);
      if (!Character.isValidCodePoint(point)) {
        return -1;
      }
      out.appendCodePoint(point);
      return unicode.end();
    }
    return -1;
  }
}
