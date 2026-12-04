package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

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
      case CFG -> RustAttributeText.cfg(text, node.span(), found);
      case SEMVER -> RustAttributeText.semver(text, node.span(), found);
      case INCLUDE -> {
        if (text.startsWith("#[doc=include_str!(") || text.startsWith("#![doc=include_str!(")) {
          found.add(node.span());
        }
      }
      default -> {}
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
      final String level = RustAttributeText.name(text);
      if (!RustAttributeText.LEVELS.contains(level)) {
        continue;
      }
      for (final String lint : RustAttributeText.split(RustAttributeText.arguments(text))) {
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
    outer.forEach(attribute -> outerKinds.add(RustAttributeText.name(RustTrees.text(attribute))));
    final boolean clash = inner.stream()
        .anyMatch(
            attribute -> outerKinds.contains(RustAttributeText.name(RustTrees.text(attribute)))
        );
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
                && "macro_use".equals(RustAttributeText.name(RustTrees.text(child)))
        );
    for (final SyntaxNode attribute : item.children()) {
      if (OUTER.equals(attribute.kind())
          && RustAttributeText.uselessLevel(
              RustTrees.text(attribute),
              "useDeclaration".equals(target.kind()),
              macroUse
          )) {
        found.add(attribute.span());
      }
    }
  }
}
