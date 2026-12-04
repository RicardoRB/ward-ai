package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;

/** Small reads on the declaration nodes of a Rust file. */
final class RustDeclarations {
  private RustDeclarations() {}

  /** The name an item declares, or the empty string. */
  static String nameOf(final SyntaxNode node) {
    final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
    return name == null ? "" : RustTrees.name(name);
  }

  /** Whether {@code child} is an outer attribute {@code #[derive(.., Clone, ..)]}. */
  static boolean derivesClone(final SyntaxNode child) {
    if (!"outerAttribute".equals(child.kind())) {
      return false;
    }
    final String text = RustTrees.text(child);
    return text.contains("derive(") && text.contains("Clone");
  }

  /** The name of the trait that an {@code impl Trait for Type} node implements. */
  static String traitName(final SyntaxNode impl) {
    final SyntaxNode path = RustTrees.child(impl, "typePath");
    final SyntaxNode name = path == null ? null : RustTrees.find(path, RustKinds.IDENTIFIER);
    return name == null ? "" : RustTrees.name(name);
  }

  /** The number of type parameters a struct, enum or alias declares. */
  static int generics(final SyntaxNode shape) {
    final SyntaxNode params = RustTrees.child(shape, "genericParams");
    return params == null ? 0 : RustTrees.all(params, "typeParam").size();
  }
}
