package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Runs {@link RustTypeFacts} over a source and lists what it states about each expression. */
final class RustTypeFixtures {
  private RustTypeFixtures() {}

  /** Every {@code expression} node of the tree, outermost first. */
  static List<SyntaxNode> expressions(final SyntaxNode tree) {
    final List<SyntaxNode> found = new ArrayList<>();
    collect(tree, found);
    return found;
  }

  private static void collect(final SyntaxNode node, final List<SyntaxNode> into) {
    if (RustKinds.EXPRESSION.equals(node.kind())) {
      into.add(node);
    }
    node.children().forEach(child -> collect(child, into));
  }

  /** The facts of {@code source} for the given expressions. */
  static UnitTypeFacts facts(final String source, final List<SyntaxNode> expressions) {
    final List<Span> spans = expressions.stream().map(SyntaxNode::span).toList();
    return new RustTypeFacts(new AntlrLanguageFrontend()).factsOf(
        RustScopeFixtures.unit(source),
        spans,
        EnumSet.of(FactKind.TYPE, FactKind.CALL)
    );
  }

  /** The rendered type of each expression of {@code source}, by its text without spaces. */
  static Map<String, String> types(final String source) {
    final List<SyntaxNode> expressions = expressions(RustScopeFixtures.tree(source));
    final UnitTypeFacts facts = facts(source, expressions);
    final Map<String, String> found = new LinkedHashMap<>();
    for (final SyntaxNode expression : expressions) {
      facts.typeOf(expression.span()).ifPresent(
          type -> found.putIfAbsent(RustTrees.text(expression), RustTypes.render(type))
      );
    }
    return found;
  }
}
