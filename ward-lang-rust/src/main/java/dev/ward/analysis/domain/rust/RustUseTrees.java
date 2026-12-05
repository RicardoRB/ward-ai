package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Reads the names a {@code use} declaration brings into scope. */
final class RustUseTrees {
  private static final String USE_TREE = "useTree";
  private static final String SIMPLE_PATH = "simplePath";
  private static final String SELF = "self";

  private RustUseTrees() {}

  /** The {@code use} tree of a declaration node, or null. */
  static SyntaxNode treeOf(final SyntaxNode declaration) {
    return RustTrees.child(declaration, USE_TREE);
  }

  /** Records {@code use} names into {@code imports}; a renamed or glob import answers nothing. */
  static void collect(
      final SyntaxNode tree,
      final List<String> prefix,
      final Map<String,
      String> imports
  ) {
    if (tree == null) {
      return;
    }
    final SyntaxNode path = RustTrees.child(tree, SIMPLE_PATH);
    final List<String> segments = new ArrayList<>(prefix);
    if (path != null) {
      RustTrees.children(path, "simplePathSegment").forEach(
          part -> segments.add(RustTrees.text(part))
      );
    }
    final List<SyntaxNode> inner = RustTrees.children(tree, USE_TREE);
    if (!inner.isEmpty()) {
      inner.forEach(child -> collect(child, segments, imports));
    } else if (path != null && RustTrees.leaf(tree, "'as'") == null
        && RustTrees.leaf(tree, "'*'") == null) {
      importName(segments, imports);
    }
  }

  private static void importName(final List<String> segments, final Map<String, String> imports) {
    final boolean self = SELF.equals(segments.get(segments.size() - 1));
    final List<String> full = self ? segments.subList(0, segments.size() - 1) : segments;
    imports.put(full.get(full.size() - 1), String.join("::", full));
  }
}
