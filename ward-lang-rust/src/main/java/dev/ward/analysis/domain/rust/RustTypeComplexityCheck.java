package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/**
 * Reports a type written in a signature, a field, a constant or a {@code let} whose complexity
 * score is above the threshold. The score adds, for each part of the type, a weight times the
 * depth of nesting: 10 for a named type, tuple, slice or array, 50 for a function pointer, 20 for
 * a trait object, and 1 for a reference, raw pointer or {@code _}. A type alias is not scored, so
 * naming a part of the type lowers the score. The signatures of trait impls are left alone,
 * because the trait fixes them.
 */
public final class RustTypeComplexityCheck extends RustSyntaxCheck {
  private static final int DEFAULT_THRESHOLD = 250;
  private static final String TYPE_PATH_FN = "typePathFn";
  private static final int NAMED = 10;
  private static final int TRAIT_OBJECT = 20;
  private static final int FUNCTION = 50;
  private static final String TYPE = "type_";
  private static final String DYN = "'dyn'";

  private final int threshold;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param threshold the highest allowed score, or zero for Clippy's default of 250
   */
  public RustTypeComplexityCheck(final String message, final int threshold) {
    super(message);
    this.threshold = threshold > 0 ? threshold : DEFAULT_THRESHOLD;
  }

  /** How one node changes the score and the nesting level. */
  private record Step(long add, long nest) {}

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    visit(root, false, found);
    return found;
  }

  private void visit(final SyntaxNode node, final boolean forced, final List<Span> found) {
    final boolean fixed = switch (node.kind()) {
      case "traitImpl" -> true;
      case "blockExpression" -> false;
      default -> forced;
    };
    final SyntaxNode type = site(node, fixed);
    if (type != null && score(type, 1) > threshold) {
      found.add(type.span());
    }
    for (final SyntaxNode child : node.children()) {
      visit(child, fixed, found);
    }
  }

  /** The type that {@code node} declares and that Clippy scores, or null. */
  private static SyntaxNode site(final SyntaxNode node, final boolean fixed) {
    return switch (node.kind()) {
      case "functionParam" -> fixed ? null : RustTrees.find(node, TYPE);
      case "functionReturnType", "constantItem", "staticItem" ->
          fixed ? null : RustTrees.child(node, TYPE);
      case "structField", "tupleField", "letStatement" -> RustTrees.child(node, TYPE);
      default -> null;
    };
  }

  private static long score(final SyntaxNode node, final long nest) {
    if (TYPE_PATH_FN.equals(node.kind())) {
      return function(node, nest);
    }
    final Step step = step(node, nest);
    long total = step.add();
    for (final SyntaxNode child : node.children()) {
      total += score(child, nest + step.nest());
    }
    return total;
  }

  /** The inputs of {@code Fn(A, B) -> C} are a tuple, and a missing output is the unit type. */
  private static long function(final SyntaxNode node, final long nest) {
    long total = NAMED * nest;
    for (final SyntaxNode child : node.children()) {
      total += TYPE.equals(child.kind()) ? score(child, nest) : score(child, nest + 1);
    }
    return RustTrees.child(node, TYPE) == null ? total + NAMED * nest : total;
  }

  private static Step step(final SyntaxNode node, final long nest) {
    return switch (node.kind()) {
      case "inferredType", "referenceType", "rawPointerType" -> new Step(1, 0);
      case "tupleType", "sliceType", "arrayType", "qualifiedPathInType" ->
          new Step(NAMED * nest, 1);
      case "traitObjectTypeOneBound" -> RustTrees.child(node, DYN) == null
          ? new Step(NAMED * nest, 1)
          : object(node, nest);
      case "traitObjectType" -> object(node, nest);
      case "bareFunctionType" -> pointer(node, nest);
      default -> new Step(0, 0);
    };
  }

  private static Step object(final SyntaxNode node, final long nest) {
    return RustTrees.find(node, "forLifetimes") == null
        ? new Step(TRAIT_OBJECT * nest, 0)
        : new Step(FUNCTION * nest, 1);
  }

  private static Step pointer(final SyntaxNode node, final long nest) {
    final SyntaxNode qualifiers = RustTrees.child(node, "functionTypeQualifiers");
    final boolean foreign = qualifiers != null && RustTrees.leaf(qualifiers, "'extern'") != null
        && !RustTrees.text(qualifiers).contains("\"Rust\"");
    return foreign ? new Step(0, 0) : new Step(FUNCTION * nest, 1);
  }
}
