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
      if (RustMissingDocsMembers.skipped(item)) {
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
      RustMissingDocsMembers.report(rules, found);
    }
  }

  private void definition(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode vis,
      final SyntaxNode definition,
      final List<Span> found
  ) {
    final boolean exported = RustMissingDocsMembers.publicly(vis);
    if (!exported && needsDocs(parent, item, definition)) {
      RustMissingDocsMembers.report(definition, found);
    }
    inside(definition, exported, found);
  }

  private static boolean needsDocs(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode definition
  ) {
    return NAMED.contains(definition.kind()) && !main(definition) && !innerDocumented(definition)
        && !RustItemDocs.of(parent, item).written();
  }

  /** The members of the definition that need documentation of their own. */
  private void inside(final SyntaxNode definition, final boolean exported, final List<Span> found) {
    switch (definition.kind()) {
      case "struct_", "union_" -> RustMissingDocsMembers.fields(definition, found);
      case "enumeration" -> RustMissingDocsMembers.variants(definition, exported, found);
      case "trait_" -> RustMissingDocsMembers.traitMembers(definition, exported, found);
      case "module" -> container(definition, found);
      case "implementation" -> RustMissingDocsMembers.inherent(definition, found);
      default -> {
        // the other definitions have no members to document
      }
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

  private static SyntaxNode definition(final SyntaxNode vis) {
    return vis.children().stream()
        .filter(child -> !VISIBILITY.equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null);
  }
}
