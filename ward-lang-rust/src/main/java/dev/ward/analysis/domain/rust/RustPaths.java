package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/** Reads the segments of an expression path such as {@code Vec::<u8>::new}. */
final class RustPaths {
  private static final String SEGMENT = "pathExprSegment";
  private static final String IN_EXPRESSION = "pathInExpression";

  private RustPaths() {}

  /**
   * The names of the segments of a {@code pathExpression} or {@code pathInExpression} node; empty
   * for a qualified path such as {@code <T as Trait>::f}.
   */
  static List<String> names(final SyntaxNode path) {
    final SyntaxNode plain = IN_EXPRESSION.equals(path.kind()) ? path : RustTrees.child(
        path,
        IN_EXPRESSION
    );
    if (plain == null) {
      return List.of();
    }
    return RustTrees.children(plain, SEGMENT).stream().map(RustPaths::name).toList();
  }

  /** Whether any segment of the path carries generic arguments. */
  static boolean hasGenerics(final SyntaxNode path) {
    final SyntaxNode plain = IN_EXPRESSION.equals(path.kind()) ? path : RustTrees.child(
        path,
        IN_EXPRESSION
    );
    return plain != null && RustTrees.children(plain, SEGMENT).stream().anyMatch(
        segment -> RustTrees.child(segment, RustKinds.GENERIC_ARGS) != null
    );
  }

  /** The name of a {@code pathExprSegment}. */
  static String name(final SyntaxNode segment) {
    final SyntaxNode name = RustTrees.child(segment, "pathIdentSegment");
    return name == null ? "" : RustTrees.text(name);
  }
}
