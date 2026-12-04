package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * Reports an {@code if let} or {@code while let} whose pattern matches every value: a name that is
 * not a constant, a static, a variant or a unit struct of this file, {@code _}, a tuple of such
 * patterns, or a reference to one. The condition is the whole {@code let}, not a term of a chain,
 * and the pattern has no alternatives and no {@code @} binding.
 */
public final class RustIrrefutableLetCheck extends RustSyntaxCheck {
  private static final Set<String> CONDITIONS = Set.of("ifExpression", "predicateLoopExpression");
  private static final Set<String> CONSTANT_LIKE =
      Set.of("constantItem", "staticItem", "enumItem", "structStruct", "tupleStruct");
  private static final String AT = "@";

  /** Creates the check with the message of each finding. */
  public RustIrrefutableLetCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final Set<String> fixed = fixedNames(root);
    return walk(root)
        .filter(node -> CONDITIONS.contains(node.kind()))
        .flatMap(condition -> RustTrees.children(condition, RustKinds.EXPRESSION).stream().limit(1))
        .filter(
            expression -> RustLeaves.of(expression).findFirst().map(RustLeaves::text).filter(
                "let"::equals
            ).isPresent()
        )
        .filter(expression -> irrefutable(RustTrees.child(expression, RustKinds.PATTERN), fixed))
        .map(expression -> RustLeaves.of(expression).findFirst().orElseThrow().span())
        .toList();
  }

  /** The names that stand for a value of a type, not for a new binding, wherever they spell one. */
  private static Set<String> fixedNames(final SyntaxNode root) {
    final Set<String> names = new HashSet<>();
    walk(root)
        .filter(node -> CONSTANT_LIKE.contains(node.kind()))
        .map(node -> RustTrees.child(node, RustKinds.IDENTIFIER))
        .filter(java.util.Objects::nonNull)
        .forEach(identifier -> names.add(RustTrees.name(identifier)));
    return names;
  }

  private static boolean irrefutable(final SyntaxNode pattern, final Set<String> fixed) {
    if (pattern == null || pattern.children().size() != 1) {
      return false;
    }
    final SyntaxNode single = RustTrees.child(pattern, RustKinds.PATTERN_NO_ALT);
    final SyntaxNode plain =
        single == null ? null : RustTrees.child(single, "patternWithoutRange");
    return plain != null && plainIrrefutable(plain, fixed);
  }

  private static boolean plainIrrefutable(final SyntaxNode plain, final Set<String> fixed) {
    final Optional<SyntaxNode> only = plain.children().stream().findFirst();
    if (only.isEmpty()) {
      return false;
    }
    final SyntaxNode node = only.get();
    return switch (node.kind()) {
      case "wildcardPattern" -> true;
      case RustKinds.IDENTIFIER_PATTERN -> binding(node, fixed);
      case "tuplePattern" -> tuple(node, fixed);
      case "referencePattern" ->
          RustTrees.children(node, "patternWithoutRange").stream()
              .allMatch(inner -> plainIrrefutable(inner, fixed));
      default -> false;
    };
  }

  private static boolean binding(final SyntaxNode node, final Set<String> fixed) {
    final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
    if (name == null || RustLeaves.of(node).anyMatch(leaf -> AT.equals(RustLeaves.text(leaf)))) {
      return false;
    }
    final String spelled = RustTrees.name(name);
    final boolean lower = Character.isLowerCase(spelled.charAt(0)) || spelled.startsWith("_");
    return lower && !fixed.contains(spelled);
  }

  private static boolean tuple(final SyntaxNode node, final Set<String> fixed) {
    final SyntaxNode items = RustTrees.child(node, "tuplePatternItems");
    return items == null
        || RustTrees.children(items, RustKinds.PATTERN).stream()
            .allMatch(item -> irrefutable(item, fixed));
  }
}
