package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * Reports an item, field or variant without documentation when it cannot be exported: an item
 * without plain {@code pub}, a field without {@code pub}, and the variants of an enum without
 * {@code pub}. A {@code pub} item may be exported, and the compiler's own lint covers those, so
 * they are left alone, as are items marked {@code #[doc(hidden)]}, {@code #[test]} or {@code
 * #[cfg(...)]}, trait impls and {@code fn main}.
 */
public final class RustMissingDocsCheck extends RustSyntaxCheck {
  private static final String VISIBILITY = "visibility";
  private static final String IDENTIFIER = "identifier";
  private static final String ASSOCIATED = "associatedItem";
  private static final String PUBLIC = "pub";
  private static final Set<String> NAMED = Set.of(
      "function_",
      "struct_",
      "enumeration",
      "union_",
      "trait_",
      "constantItem",
      "staticItem",
      "typeAlias",
      "module"
  );
  private static final Set<String> SKIPPED_ATTRIBUTES =
      Set.of("#[test]", "#[doc(hidden)]", "#[macro_export]");

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   */
  public RustMissingDocsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    container(root, found);
    return found;
  }

  private void container(final SyntaxNode node, final List<Span> found) {
    for (final SyntaxNode item : RustTrees.children(node, "item")) {
      if (skipped(item)) {
        continue;
      }
      final SyntaxNode macro = RustTrees.child(item, "macroItem");
      if (macro != null) {
        rules(node, item, macro, found);
        continue;
      }
      final SyntaxNode vis = RustTrees.child(item, "visItem");
      final SyntaxNode definition = vis == null ? null : definition(vis);
      if (definition != null) {
        definition(node, item, vis, definition, found);
      }
    }
  }

  private static void rules(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode macro,
      final List<Span> found
  ) {
    final SyntaxNode rules = RustTrees.child(macro, "macroRulesDefinition");
    if (rules != null && !RustItemDocs.of(parent, item).written()) {
      report(rules, found);
    }
  }

  private void definition(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode vis,
      final SyntaxNode definition,
      final List<Span> found
  ) {
    final boolean exported = publicly(vis);
    final String kind = definition.kind();
    if (!exported && NAMED.contains(kind) && !main(definition) && !innerDocumented(definition)
        && !RustItemDocs.of(parent, item).written()) {
      report(definition, found);
    }
    switch (kind) {
      case "struct_", "union_" -> fields(definition, found);
      case "enumeration" -> variants(definition, exported, found);
      case "trait_" -> traitMembers(definition, exported, found);
      case "module" -> container(definition, found);
      case "implementation" -> inherent(definition, found);
      default -> {}
    }
  }

  /** Reports the name of {@code node}; an item without one, like {@code const _}, has no name to document. */
  private static void report(final SyntaxNode node, final List<Span> found) {
    final SyntaxNode name = RustTrees.child(node, IDENTIFIER);
    if (name != null) {
      found.add(name.span());
    }
  }

  /**
   * Whether a module may carry its documentation inside: a {@code mod x;} takes the inner comments
   * of its own file, which this check does not read, and an inline one may hold {@code //!} lines.
   */
  private static boolean innerDocumented(final SyntaxNode definition) {
    if (!"module".equals(definition.kind())) {
      return false;
    }
    return RustTrees.child(definition, "'{'") == null
        || RustTrees.children(definition, "comment").stream()
            .anyMatch(comment -> RustTrees.text(comment).startsWith("//!"));
  }

  private static boolean main(final SyntaxNode definition) {
    return "function_".equals(definition.kind())
        && "main".equals(RustTrees.name(RustTrees.child(definition, IDENTIFIER)));
  }

  private static void fields(final SyntaxNode definition, final List<Span> found) {
    final SyntaxNode owner = "union_".equals(definition.kind())
        ? definition
        : RustTrees.child(definition, "structStruct");
    final SyntaxNode list = owner == null ? null : RustTrees.child(owner, "structFields");
    if (list == null) {
      return;
    }
    for (final SyntaxNode field : RustTrees.children(list, "structField")) {
      if (!publicly(field) && undocumented(owner, list, field)) {
        report(field, found);
      }
    }
  }

  private static void variants(
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    final SyntaxNode list = RustTrees.child(definition, "enumItems");
    if (exported || list == null) {
      return;
    }
    for (final SyntaxNode variant : RustTrees.children(list, "enumItem")) {
      if (undocumented(definition, list, variant)) {
        report(variant, found);
      }
      final SyntaxNode owner = RustTrees.child(variant, "enumItemStruct");
      final SyntaxNode fields = owner == null ? null : RustTrees.child(owner, "structFields");
      if (fields != null) {
        for (final SyntaxNode field : RustTrees.children(fields, "structField")) {
          if (undocumented(owner, fields, field)) {
            report(field, found);
          }
        }
      }
    }
  }

  /**
   * Whether {@code member} of {@code list} has no documentation and is not hidden from the lint.
   * The comment before the first member sits before the list, in {@code owner}.
   */
  private static boolean undocumented(
      final SyntaxNode owner,
      final SyntaxNode list,
      final SyntaxNode member
  ) {
    if (skipped(member) || RustItemDocs.of(list, member).written()) {
      return false;
    }
    final boolean first = list.children().stream()
        .filter(child -> !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null) == member;
    return !(first && RustItemDocs.of(owner, list).written());
  }

  private static void traitMembers(
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    if (!exported) {
      members(definition, true, found);
    }
  }

  private static void inherent(final SyntaxNode definition, final List<Span> found) {
    final SyntaxNode body = RustTrees.child(definition, "inherentImpl");
    if (body != null) {
      members(body, false, found);
    }
  }

  /** The functions and constants of a trait or inherent impl that need documentation. */
  private static void members(final SyntaxNode body, final boolean all, final List<Span> found) {
    for (final SyntaxNode member : RustTrees.children(body, ASSOCIATED)) {
      final SyntaxNode definition = member.children().stream()
          .filter(child -> "function_".equals(child.kind()) || "constantItem".equals(child.kind()))
          .findFirst()
          .orElse(null);
      if (definition != null && (all || !publicly(member)) && !skipped(member)
          && !RustItemDocs.of(body, member).written()) {
        report(definition, found);
      }
    }
  }

  private static boolean publicly(final SyntaxNode holder) {
    final SyntaxNode vis = RustTrees.child(holder, VISIBILITY);
    return vis != null && PUBLIC.equals(RustTrees.text(vis));
  }

  private static SyntaxNode definition(final SyntaxNode vis) {
    return vis.children().stream()
        .filter(child -> !VISIBILITY.equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null);
  }

  /** Whether an attribute of the node hides it from the lint: a test, a cfg or hidden docs. */
  private static boolean skipped(final SyntaxNode holder) {
    return holder.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .map(RustTrees::text)
        .anyMatch(text -> text.startsWith("#[cfg") || SKIPPED_ATTRIBUTES.contains(text));
  }
}
