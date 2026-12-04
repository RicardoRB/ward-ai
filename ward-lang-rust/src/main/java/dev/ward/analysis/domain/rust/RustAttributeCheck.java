package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The lints about attributes that a file's syntax decides: a lint level repeated on one item,
 * inner and outer attributes of one kind on one item, a {@code cfg} with a single condition, a
 * {@code deprecated} version that is not semantic, a lint attribute on a {@code use}, and a file
 * included in documentation without {@code cfg_attr}. The {@code lint} option names which one runs.
 */
public final class RustAttributeCheck extends RustSyntaxCheck {
  private static final String DUPLICATED = "duplicated-attributes";
  private static final String MIXED = "mixed-attributes-style";
  private static final String CFG = "non-minimal-cfg";
  private static final String SEMVER = "deprecated-semver";
  private static final String USELESS = "useless-attribute";
  private static final String INCLUDE = "doc-include-without-cfg";
  private static final String OUTER = "outerAttribute";
  private static final String INNER = "innerAttribute";
  private static final String ITEM = "item";
  private static final Set<String> LEVELS = Set.of("allow", "warn", "deny", "forbid", "expect");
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

  private final String lint;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustAttributeCheck(final String message, final String lint) {
    super(message);
    if (!List.of(DUPLICATED, MIXED, CFG, SEMVER, USELESS, INCLUDE).contains(lint)) {
      throw new IllegalArgumentException("unknown attribute lint: " + lint);
    }
    this.lint = lint;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    walk(root).forEach(node -> visit(node, found));
    return found;
  }

  private void visit(final SyntaxNode node, final List<Span> found) {
    final String kind = node.kind();
    if (OUTER.equals(kind) || INNER.equals(kind)) {
      attribute(node, found);
    } else if (ITEM.equals(kind) && (MIXED.equals(lint) || USELESS.equals(lint))) {
      item(node, found);
    }
    if (DUPLICATED.equals(lint) && ownsAttributes(node)) {
      duplicated(owned(node), found);
    }
  }

  private static boolean ownsAttributes(final SyntaxNode node) {
    return ITEM.equals(node.kind()) || "crate".equals(node.kind())
        || node.children().stream().anyMatch(child -> OUTER.equals(child.kind()));
  }

  private void attribute(final SyntaxNode node, final List<Span> found) {
    final String text = RustTrees.text(node);
    switch (lint) {
      case CFG -> cfg(text, node.span(), found);
      case SEMVER -> semver(text, node.span(), found);
      case INCLUDE -> {
        if (text.startsWith("#[doc=include_str!(") || text.startsWith("#![doc=include_str!(")) {
          found.add(node.span());
        }
      }
      default -> {}
    }
  }

  private static String name(final String text) {
    final Matcher matcher = NAME.matcher(text);
    return matcher.find() ? matcher.group(1) : "";
  }

  /** The text between the first {@code (} and the {@code )} that closes it, or empty. */
  private static String arguments(final String text) {
    final int open = text.indexOf('(');
    final int close = text.lastIndexOf(')');
    return open < 0 || close < open ? "" : text.substring(open + 1, close);
  }

  /** Splits at the commas that are not inside brackets or strings. */
  private static List<String> split(final String text) {
    final List<String> parts = new ArrayList<>();
    int depth = 0;
    int start = 0;
    boolean quoted = false;
    for (int at = 0; at < text.length(); at++) {
      final char character = text.charAt(at);
      if (character == '"' && (at == 0 || text.charAt(at - 1) != '\\')) {
        quoted = !quoted;
      } else if (!quoted && "([{".indexOf(character) >= 0) {
        depth++;
      } else if (!quoted && ")]}".indexOf(character) >= 0) {
        depth--;
      } else if (!quoted && depth == 0 && character == ',') {
        parts.add(text.substring(start, at));
        start = at + 1;
      }
    }
    final String last = text.substring(start);
    if (!last.isEmpty()) {
      parts.add(last);
    }
    return parts;
  }

  private static void cfg(final String text, final Span span, final List<Span> found) {
    if ("cfg".equals(name(text))) {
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

  private static void semver(final String text, final Span span, final List<Span> found) {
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

  /** The attributes of an owner, in source order: outer, then inner. */
  private static List<SyntaxNode> owned(final SyntaxNode node) {
    final List<SyntaxNode> all = new ArrayList<>();
    node.children().stream()
        .filter(child -> OUTER.equals(child.kind()) || INNER.equals(child.kind()))
        .forEach(all::add);
    if (ITEM.equals(node.kind())) {
      node.children().forEach(child -> inner(child, all));
    }
    return all;
  }

  private static void inner(final SyntaxNode node, final List<SyntaxNode> all) {
    for (final SyntaxNode child : node.children()) {
      if (INNER.equals(child.kind())) {
        all.add(child);
      } else if (!ITEM.equals(child.kind()) && !"statements".equals(child.kind())
          && !OUTER.equals(child.kind())) {
        inner(child, all);
      }
    }
  }

  private static void duplicated(final List<SyntaxNode> attributes, final List<Span> found) {
    final Set<String> seen = new HashSet<>();
    for (final SyntaxNode attribute : attributes) {
      final String text = RustTrees.text(attribute);
      final String level = name(text);
      if (!LEVELS.contains(level)) {
        continue;
      }
      for (final String lint : split(arguments(text))) {
        if (!lint.startsWith("reason") && !seen.add(level + ":" + lint)) {
          found.add(attribute.span());
        }
      }
    }
  }

  private void item(final SyntaxNode item, final List<Span> found) {
    if (MIXED.equals(lint)) {
      mixed(item, found);
    } else {
      useless(item, found);
    }
  }

  private static void mixed(final SyntaxNode item, final List<Span> found) {
    final List<SyntaxNode> outer = new ArrayList<>();
    final List<SyntaxNode> inner = new ArrayList<>();
    item.children().stream().filter(child -> OUTER.equals(child.kind())).forEach(outer::add);
    inner(item, inner);
    final Set<String> outerKinds = new HashSet<>();
    outer.forEach(attribute -> outerKinds.add(name(RustTrees.text(attribute))));
    final boolean clash = inner.stream()
        .anyMatch(attribute -> outerKinds.contains(name(RustTrees.text(attribute))));
    if (clash) {
      found.add(outer.get(0).span());
    }
  }

  private static void useless(final SyntaxNode item, final List<Span> found) {
    final SyntaxNode target = item.children().stream()
        .filter(child -> "visItem".equals(child.kind()))
        .flatMap(child -> child.children().stream())
        .filter(
            child -> "useDeclaration".equals(child.kind()) || "externCrate".equals(child.kind())
        )
        .findFirst()
        .orElse(null);
    if (target == null) {
      return;
    }
    final boolean macroUse = item.children().stream()
        .anyMatch(
            child -> OUTER.equals(child.kind())
                && "macro_use".equals(name(RustTrees.text(child)))
        );
    for (final SyntaxNode attribute : item.children()) {
      if (OUTER.equals(attribute.kind())
          && uselessLevel(
              RustTrees.text(attribute),
              "useDeclaration".equals(target.kind()),
              macroUse
          )) {
        found.add(attribute.span());
      }
    }
  }

  private static boolean uselessLevel(
      final String text,
      final boolean use,
      final boolean macroUse
  ) {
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
    if (segments.length == 1) {
      return USE_RUSTC_EXCEPTIONS.contains(segments[0]);
    }
    if (segments.length == 2 && "clippy".equals(segments[0])) {
      return USE_CLIPPY_EXCEPTIONS.contains(segments[1]);
    }
    return true;
  }

  private static boolean exemptCrate(final String lint, final boolean macroUse) {
    return "unused_extern_crates".equals(lint) || "unused_imports".equals(lint) && macroUse;
  }
}
