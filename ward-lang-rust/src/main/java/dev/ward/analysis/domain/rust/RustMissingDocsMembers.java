package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;

/** The fields, variants and associated items that {@link RustMissingDocsCheck} looks at. */
final class RustMissingDocsMembers {
  private static final String VISIBILITY = "visibility";
  private static final String IDENTIFIER = "identifier";
  private static final String ASSOCIATED = "associatedItem";
  private static final String PUBLIC = "pub";
  private static final Set<String> SKIPPED_ATTRIBUTES =
      Set.of("#[test]", "#[doc(hidden)]", "#[macro_export]");

  private RustMissingDocsMembers() {}

  /** Reports the name of {@code node}; an item without one, like {@code const _}, has no name to document. */
  static void report(final SyntaxNode node, final List<Span> found) {
    final SyntaxNode name = RustTrees.child(node, IDENTIFIER);
    if (name != null) {
      found.add(name.span());
    }
  }

  static void fields(final SyntaxNode definition, final List<Span> found) {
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

  static void variants(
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
  static boolean undocumented(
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

  static void traitMembers(
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    if (!exported) {
      members(definition, true, found);
    }
  }

  static void inherent(final SyntaxNode definition, final List<Span> found) {
    final SyntaxNode body = RustTrees.child(definition, "inherentImpl");
    if (body != null) {
      members(body, false, found);
    }
  }

  /** The functions and constants of a trait or inherent impl that need documentation. */
  static void members(final SyntaxNode body, final boolean all, final List<Span> found) {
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

  static boolean publicly(final SyntaxNode holder) {
    final SyntaxNode vis = RustTrees.child(holder, VISIBILITY);
    return vis != null && PUBLIC.equals(RustTrees.text(vis));
  }

  /** Whether an attribute of the node hides it from the lint: a test, a cfg or hidden docs. */
  static boolean skipped(final SyntaxNode holder) {
    return holder.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .map(RustTrees::text)
        .anyMatch(text -> text.startsWith("#[cfg") || SKIPPED_ATTRIBUTES.contains(text));
  }
}
