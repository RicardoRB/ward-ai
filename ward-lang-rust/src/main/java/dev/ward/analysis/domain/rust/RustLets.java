package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;

/** Reads a {@code let} statement of the form {@code let [mut] name [: Type] [= init];}. */
final class RustLets {
  private static final String LET_STATEMENT = "letStatement";

  /** The parts of a simple let: its name, whether it is {@code mut}, the type text and the value. */
  record Let(String name, boolean mutable, String type, SyntaxNode init) {}

  private RustLets() {}

  /** The simple let that {@code statement} (a statement or its let) is, if it is one. */
  static Optional<Let> simple(final SyntaxNode statement) {
    final SyntaxNode let =
        LET_STATEMENT.equals(statement.kind())
            ? statement
            : RustTrees.child(statement, LET_STATEMENT);
    final SyntaxNode pattern = let == null ? null : RustTrees.child(let, RustKinds.PATTERN_NO_ALT);
    final SyntaxNode binding =
        pattern == null ? null : RustTrees.find(pattern, RustKinds.IDENTIFIER_PATTERN);
    if (binding == null || !RustTrees.text(binding).equals(RustTrees.text(pattern))) {
      return Optional.empty();
    }
    final SyntaxNode name = RustTrees.child(binding, RustKinds.IDENTIFIER);
    if (name == null) {
      return Optional.empty();
    }
    return Optional.of(
        new Let(
            RustTrees.name(name),
            RustTrees.child(binding, RustKinds.MUT) != null,
            RustTypeNames.declaredText(let),
            initializer(let)
        )
    );
  }

  private static SyntaxNode initializer(final SyntaxNode let) {
    final List<SyntaxNode> parts = let.children();
    for (int index = 0; index + 1 < parts.size(); index++) {
      if (RustTrees.isToken(parts.get(index), RustKinds.EQUALS)) {
        return parts.get(index + 1);
      }
    }
    return null;
  }
}
