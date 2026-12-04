package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The reading of attribute text for {@link RustAttributeCheck}: arguments, cfg and exemptions. */
final class RustAttributeText {
  static final Set<String> LEVELS = Set.of("allow", "warn", "deny", "forbid", "expect");
  private static final String CFG = "cfg";
  private static final char QUOTE = '"';
  private static final char BACKSLASH = '\\';
  private static final char COMMA = ',';
  private static final int SINGLE = 1;
  private static final int PAIR = 2;
  private static final Pattern SEMVER_FORM = Pattern.compile(
      "(?:0|[1-9]\\d*)\\.(?:0|[1-9]\\d*)\\.(?:0|[1-9]\\d*)"
          + "(?:-[0-9A-Za-z-]+(?:\\.[0-9A-Za-z-]+)*)?(?:\\+[0-9A-Za-z-]+(?:\\.[0-9A-Za-z-]+)*)?"
  );
  private static final Pattern NAME = Pattern.compile("^#!?\\[([A-Za-z_][\\w:]*)");
  private static final Set<String> USE_RUSTC_EXCEPTIONS = Set.of(
      "ambiguous_glob_reexports",
      "dead_code",
      "deprecated",
      "deprecated_in_future",
      "exported_private_dependencies",
      "hidden_glob_reexports",
      "unreachable_pub",
      "unused",
      "unused_braces",
      "unused_import_braces",
      "unused_imports",
      "redundant_imports"
  );
  private static final Set<String> USE_CLIPPY_EXCEPTIONS = Set.of(
      "wildcard_imports",
      "enum_glob_use",
      "redundant_pub_crate",
      "macro_use_imports",
      "unsafe_removed_from_name",
      "module_name_repetitions",
      "single_component_path_imports",
      "disallowed_types",
      "unused_trait_names",
      "allow_attributes"
  );

  private RustAttributeText() {}

  static String name(final String text) {
    final Matcher matcher = NAME.matcher(text);
    return matcher.find() ? matcher.group(1) : "";
  }

  /** The text between the first {@code (} and the {@code )} that closes it, or empty. */
  static String arguments(final String text) {
    final int open = text.indexOf('(');
    final int close = text.lastIndexOf(')');
    return open < 0 || close < open ? "" : text.substring(open + 1, close);
  }

  /** Splits at the commas that are not inside brackets or strings. */
  static List<String> split(final String text) {
    final List<String> parts = new ArrayList<>();
    int depth = 0;
    int start = 0;
    boolean quoted = false;
    for (int at = 0; at < text.length(); at++) {
      final char character = text.charAt(at);
      if (character == QUOTE && (at == 0 || text.charAt(at - 1) != BACKSLASH)) {
        quoted = !quoted;
      } else if (!quoted) {
        depth += depthChange(character);
        if (depth == 0 && character == COMMA) {
          parts.add(text.substring(start, at));
          start = at + 1;
        }
      }
    }
    final String last = text.substring(start);
    if (!last.isEmpty()) {
      parts.add(last);
    }
    return parts;
  }

  private static int depthChange(final char character) {
    if ("([{".indexOf(character) >= 0) {
      return 1;
    }
    return ")]}".indexOf(character) >= 0 ? -1 : 0;
  }

  static void cfg(final String text, final Span span, final List<Span> found) {
    if (CFG.equals(name(text))) {
      nested(split(arguments(text)), span, found);
    }
  }

  private static void nested(final List<String> items, final Span span, final List<Span> found) {
    for (final String item : items) {
      final boolean any = item.startsWith("any(") && item.endsWith(")");
      final boolean all = item.startsWith("all(") && item.endsWith(")");
      if (any || all) {
        final List<String> inner = split(arguments(item));
        nested(inner, span, found);
        if (inner.size() == 1 || inner.isEmpty() && all) {
          found.add(span);
        }
      }
    }
  }

  static void semver(final String text, final Span span, final List<Span> found) {
    if (!"deprecated".equals(name(text))) {
      return;
    }
    for (final String item : split(arguments(text))) {
      if (item.startsWith("since=\"") && item.endsWith("\"")) {
        final String value = item.substring("since=\"".length(), item.length() - 1);
        if (!"TBD".equals(value) && !"CURRENT_RUSTC_VERSION".equals(value)
            && !SEMVER_FORM.matcher(value).matches()) {
          found.add(span);
        }
      }
    }
  }

  static boolean uselessLevel(final String text, final boolean use, final boolean macroUse) {
    if (!LEVELS.contains(name(text))) {
      return false;
    }
    for (final String lint : split(arguments(text))) {
      if (use ? exemptUse(lint) : exemptCrate(lint, macroUse)) {
        return false;
      }
    }
    return true;
  }

  private static boolean exemptUse(final String lint) {
    final String path = lint.contains("=") ? lint.substring(0, lint.indexOf('=')) : lint;
    final String[] segments = path.split("::", -1);
    if (segments.length == SINGLE) {
      return USE_RUSTC_EXCEPTIONS.contains(segments[0]);
    }
    if (segments.length == PAIR && "clippy".equals(segments[0])) {
      return USE_CLIPPY_EXCEPTIONS.contains(segments[1]);
    }
    return true;
  }

  private static boolean exemptCrate(final String lint, final boolean macroUse) {
    return "unused_extern_crates".equals(lint) || "unused_imports".equals(lint) && macroUse;
  }
}
