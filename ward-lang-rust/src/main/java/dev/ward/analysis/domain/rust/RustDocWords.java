package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Finds the words of documentation text that name code and stand outside backticks: a word with
 * {@code _} or {@code ::}, a camel-case word, a call such as {@code foo()}, and a bare URL.
 */
final class RustDocWords {
  private static final Set<String> VALID = Set.of(
      "KiB",
      "MiB",
      "GiB",
      "TiB",
      "PiB",
      "EiB",
      "MHz",
      "GHz",
      "THz",
      "AccessKit",
      "CoAP",
      "CoreFoundation",
      "CoreGraphics",
      "CoreText",
      "DevOps",
      "Direct2D",
      "Direct3D",
      "DirectWrite",
      "DirectX",
      "ECMAScript",
      "GPLv2",
      "GPLv3",
      "GitHub",
      "GitLab",
      "IPv4",
      "IPv6",
      "InfiniBand",
      "RoCE",
      "ClojureScript",
      "CoffeeScript",
      "JavaScript",
      "PostScript",
      "PureScript",
      "TypeScript",
      "PowerPC",
      "PowerShell",
      "WebAssembly",
      "NaN",
      "NaNs",
      "OAuth",
      "GraphQL",
      "SQLite",
      "MySQL",
      "PostgreSQL",
      "MariaDB",
      "MongoDB",
      "OCaml",
      "OpenAL",
      "OpenDNS",
      "OpenGL",
      "OpenMP",
      "OpenSSH",
      "OpenSSL",
      "OpenStreetMap",
      "OpenTelemetry",
      "OpenType",
      "WebAuthn",
      "WebGL",
      "WebGL2",
      "WebGPU",
      "WebRTC",
      "WebSocket",
      "WebTransport",
      "WebP",
      "OpenExr",
      "YCbCr",
      "sRGB",
      "TensorFlow",
      "TrueType",
      "iOS",
      "macOS",
      "FreeBSD",
      "NetBSD",
      "OpenBSD",
      "NixOS",
      "TeX",
      "LaTeX",
      "BibTeX",
      "BibLaTeX",
      "MinGW",
      "CamelCase",
      "x86_64",
      "CommonMark",
      "IntelliJ"
  );
  private static final Pattern LINK_DESTINATION = Pattern.compile(
      "\\]\\([^)]*\\)|\\]\\[[^\\]]*\\]"
  );
  private static final Pattern EXTERNAL_LINK = Pattern.compile("\\[[^\\]]*\\]\\(https?://[^)]*\\)");
  private static final Pattern DEFINITION = Pattern.compile("^\\s*\\[[^\\]]+\\]:.*$");
  private static final Pattern QUOTE = Pattern.compile("^\\s{0,3}>");
  private static final Pattern URL = Pattern.compile("^[A-Za-z][A-Za-z0-9+.\\-]*://[^/?#\\s]+.*");
  private static final Pattern SEPARATOR = Pattern.compile("[\\s']+");
  private static final String COLONS = "::";
  private static final String CALL = "()";

  private RustDocWords() {}

  /** The words of the block's text that need backticks or angle brackets. */
  static List<Span> words(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      final String text = prepared(row.text());
      if (row.code() || QUOTE.matcher(text).find() || DEFINITION.matcher(text).matches()
          || text.indexOf('`') >= 0) {
        continue;
      }
      final Matcher separator = SEPARATOR.matcher(text);
      int start = 0;
      while (start <= text.length()) {
        final boolean more = separator.find(start);
        final int end = more ? separator.start() : text.length();
        word(row, text, start, end, found);
        if (!more) {
          break;
        }
        start = separator.end();
      }
    }
    return found;
  }

  private static String prepared(final String text) {
    final String linked = blank(EXTERNAL_LINK, text);
    return blank(LINK_DESTINATION, linked);
  }

  private static String blank(final Pattern pattern, final String text) {
    final Matcher matcher = pattern.matcher(text);
    final char[] chars = text.toCharArray();
    while (matcher.find()) {
      java.util.Arrays.fill(chars, matcher.start(), matcher.end(), ' ');
    }
    return new String(chars);
  }

  private static void word(
      final RustDocMarkdown.Row row,
      final String text,
      final int from,
      final int to,
      final List<Span> found
  ) {
    final String original = text.substring(from, to);
    int end = trimmedEnd(original, original.length());
    if (end + 2 <= original.length() && original.startsWith(CALL, end)) {
      end += 2;
    }
    int begin = 0;
    while (begin < end && !keeps(original.charAt(begin))) {
      begin++;
    }
    String word = original.substring(begin, end);
    if (word.startsWith(":") && !word.startsWith(COLONS)) {
      word = word.replaceFirst("^:+", "");
    }
    if (word.endsWith(":") && !word.endsWith(COLONS)) {
      word = word.replaceFirst(":+$", "");
    }
    if (word.isEmpty() || VALID.contains(word) || word.chars().allMatch(c -> c == ':')) {
      return;
    }
    final int shift = original.indexOf(word, begin);
    final int offset = from + Math.max(shift, 0);
    if (report(word)) {
      found.add(row.line().span(offset, word.length()));
    }
  }

  private static int trimmedEnd(final String word, final int length) {
    int end = length;
    while (end > 0 && !keeps(word.charAt(end - 1))) {
      end--;
    }
    return end;
  }

  private static boolean keeps(final char character) {
    return Character.isLetterOrDigit(character) || character == ':';
  }

  private static boolean report(final String word) {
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
    if (word.endsWith("ified") && upper(word.substring(0, word.length() - 5))) {
      return word.substring(0, word.length() - 5);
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
