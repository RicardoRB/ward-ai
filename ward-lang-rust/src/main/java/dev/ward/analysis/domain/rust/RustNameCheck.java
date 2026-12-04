package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/**
 * The lints about the names and the shape of items: acronyms in capitals, a parameter named like
 * another with an underscore, items after statements, too many bool fields or parameters, and the
 * names of enum variants and struct fields. Acronym and variant name lints
 * report only private items, because Ward cannot see which public items a crate exports. The {@code lint} option names which
 * one runs; {@code max} is the limit of the bool lints.
 */
public final class RustNameCheck extends RustSyntaxCheck {
  private static final String ACRONYMS = "upper-case-acronyms";
  private static final String UNDERSCORE = "duplicate-underscore-argument";
  private static final String AFTER_STATEMENTS = "items-after-statements";
  private static final String STRUCT_BOOLS = "struct-excessive-bools";
  private static final String PARAM_BOOLS = "fn-params-excessive-bools";
  private static final String VARIANTS = "enum-variant-names";
  private static final String FIELDS = "struct-field-names";
  private static final List<String> LINTS =
      List.of(ACRONYMS, UNDERSCORE, AFTER_STATEMENTS, STRUCT_BOOLS, PARAM_BOOLS, VARIANTS, FIELDS);
  private static final String ITEM = "item";
  private static final String VIS_ITEM = "visItem";
  private static final String IDENTIFIER = "identifier";
  private static final String FUNCTION = "function_";

  private final String lint;
  private final int max;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @param max the most bool fields or parameters allowed
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustNameCheck(final String message, final String lint, final int max) {
    super(message);
    if (!LINTS.contains(lint)) {
      throw new IllegalArgumentException("unknown name lint: " + lint);
    }
    this.lint = lint;
    this.max = max;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    walk(root).forEach(node -> visit(node, found));
    return found;
  }

  private void visit(final SyntaxNode node, final List<Span> found) {
    if (ITEM.equals(node.kind())) {
      item(node, found);
    } else if (FUNCTION.equals(node.kind()) && UNDERSCORE.equals(lint)) {
      RustNameSimpleLints.underscores(node, found);
    } else if ("statements".equals(node.kind()) && AFTER_STATEMENTS.equals(lint)) {
      RustNameSimpleLints.afterStatements(node, found);
    }
  }

  private void item(final SyntaxNode item, final List<Span> found) {
    final SyntaxNode vis = RustTrees.child(item, VIS_ITEM);
    if (vis == null || vis.children().isEmpty()) {
      return;
    }
    final boolean exported = exported(vis);
    final SyntaxNode definition = vis.children().stream()
        .filter(child -> !"visibility".equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null);
    if (definition == null) {
      return;
    }
    switch (lint) {
      case ACRONYMS -> RustNameSimpleLints.acronyms(definition, exported, found);
      case STRUCT_BOOLS -> RustNameBools.structBools(item, vis, definition, max, found);
      case VARIANTS -> RustNameVariants.variants(vis, definition, exported, found);
      case FIELDS -> RustNameFields.fields(vis, definition, found);
      case PARAM_BOOLS -> RustNameBools.paramBools(definition, max, found);
      default -> {}
    }
  }

  /** Whether the item is plain {@code pub}, so that it may be exported. */
  private static boolean exported(final SyntaxNode vis) {
    final SyntaxNode visibility = RustTrees.child(vis, "visibility");
    return visibility != null && "pub".equals(RustTrees.text(visibility));
  }

  static String name(final SyntaxNode definition) {
    final SyntaxNode identifier = RustTrees.find(definition, IDENTIFIER);
    return identifier == null ? "" : RustTrees.name(identifier);
  }
}
