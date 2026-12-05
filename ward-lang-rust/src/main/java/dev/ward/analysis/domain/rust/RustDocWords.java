package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.Arrays;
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
  private static final Pattern SEPARATOR = Pattern.compile("[\\s']+");
  private static final String COLONS = "::";
  private static final String CALL = "()";

  private RustDocWords() {}

  /** The words of the block's text that need backticks or angle brackets. */
  static List<Span> words(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      final String text = blank(LINK_DESTINATION, blank(EXTERNAL_LINK, row.text()));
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

  private static String blank(final Pattern pattern, final String text) {
    final Matcher matcher = pattern.matcher(text);
    final char[] chars = text.toCharArray();
    while (matcher.find()) {
      Arrays.fill(chars, matcher.start(), matcher.end(), ' ');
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
    final int end = callEnd(original);
    final int begin = firstKept(original, end);
    final String word = trimColons(original.substring(begin, end));
    if (word.isEmpty() || VALID.contains(word) || word.chars().allMatch(c -> c == ':')) {
      return;
    }
    final int shift = original.indexOf(word, begin);
    final int offset = from + Math.max(shift, 0);
    if (RustDocCodeWords.report(word)) {
      found.add(row.line().span(offset, word.length()));
    }
  }

  private static int callEnd(final String original) {
    int end = original.length();
    while (end > 0 && !keeps(original.charAt(end - 1))) {
      end--;
    }
    final boolean call = end + CALL.length() <= original.length() && original.startsWith(CALL, end);
    return call ? end + CALL.length() : end;
  }

  private static int firstKept(final String original, final int end) {
    int begin = 0;
    while (begin < end && !keeps(original.charAt(begin))) {
      begin++;
    }
    return begin;
  }

  private static String trimColons(final String word) {
    String result = word;
    if (result.startsWith(":") && !result.startsWith(COLONS)) {
      result = result.replaceFirst("^:+", "");
    }
    if (result.endsWith(":") && !result.endsWith(COLONS)) {
      result = result.replaceFirst(":+$", "");
    }
    return result;
  }

  private static boolean keeps(final char character) {
    return Character.isLetterOrDigit(character) || character == ':';
  }
}
