package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** The lints about acronyms, duplicate underscore arguments and items after statements. */
final class RustNameSimpleLints {
  private static final String IDENTIFIER = "identifier";
  private static final String STATEMENT = "statement";
  private static final String ITEM = "item";
  private static final String ENUMERATION = "enumeration";
  private static final int ACRONYM_LENGTH = 2;
  private static final int MIN_STATEMENTS = 2;

  private RustNameSimpleLints() {}

  static void acronyms(
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    final Set<String> kinds = Set.of("struct_", "enumeration", "trait_", "typeAlias");
    if (exported || !kinds.contains(definition.kind())) {
      return;
    }
    final SyntaxNode identifier = RustTrees.find(definition, IDENTIFIER);
    if (identifier != null && allUpper(RustTrees.name(identifier))) {
      found.add(identifier.span());
    }
    if (ENUMERATION.equals(definition.kind())) {
      for (final SyntaxNode variant : RustTrees.all(definition, "enumItem")) {
        final SyntaxNode named = RustTrees.child(variant, IDENTIFIER);
        if (named != null && allUpper(RustTrees.name(named))) {
          found.add(named.span());
        }
      }
    }
  }

  private static boolean allUpper(final String name) {
    return name.length() > ACRONYM_LENGTH && name.chars().allMatch(c -> c >= 'A' && c <= 'Z');
  }

  static void underscores(final SyntaxNode function, final List<Span> found) {
    final Map<String, Span> registered = new HashMap<>();
    for (final SyntaxNode param : params(function)) {
      final SyntaxNode pattern = RustTrees.find(param, "identifierPattern");
      if (pattern == null || RustTrees.text(pattern).contains("@")
          || RustTrees.find(param, "functionParamPattern") == null) {
        continue;
      }
      final String name = RustTrees.name(RustTrees.child(pattern, IDENTIFIER));
      if (name.startsWith("_")) {
        final Span earlier = registered.get(name.substring(1));
        if (earlier != null) {
          found.add(earlier);
        }
      } else {
        registered.put(name, param.span());
      }
    }
  }

  static void afterStatements(final SyntaxNode statements, final List<Span> found) {
    final List<SyntaxNode> all = statements.children().stream()
        .filter(child -> STATEMENT.equals(child.kind()))
        .toList();
    if (all.size() < MIN_STATEMENTS) {
      return;
    }
    boolean leading = true;
    for (final SyntaxNode statement : all) {
      final SyntaxNode item = RustTrees.child(statement, ITEM);
      final boolean isItem = item != null && itemStatement(item);
      if (!isItem) {
        leading = false;
      } else if (!leading && !macroRules(item)) {
        found.add(item.span());
      }
    }
  }

  /** Whether the statement is an item, not a macro call that the grammar files under items. */
  private static boolean itemStatement(final SyntaxNode item) {
    final SyntaxNode macro = RustTrees.child(item, "macroItem");
    return macro == null || RustTrees.find(macro, "macroInvocationSemi") == null;
  }

  private static boolean macroRules(final SyntaxNode item) {
    return RustTrees.child(item, "macroItem") != null;
  }

  /** The parameters the function declares itself, not those of a function nested in its body. */
  static List<SyntaxNode> params(final SyntaxNode function) {
    final SyntaxNode list = RustTrees.child(function, "functionParameters");
    return list == null ? List.of() : RustTrees.children(list, "functionParam");
  }
}
