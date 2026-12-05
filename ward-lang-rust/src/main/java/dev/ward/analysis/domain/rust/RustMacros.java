package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Map;

/** The type of a macro invocation: {@code vec!} and the macros of std with a fixed result. */
final class RustMacros {
  private static final Map<String, String> FORMATS =
      Map.ofEntries(
          Map.entry("format", "String"),
          Map.entry("matches", "bool"),
          Map.entry("line", "u32"),
          Map.entry("column", "u32")
      );
  private static final String VEC = "vec";
  private static final int SINGLE = 1;

  private final RustFileIndex index;
  private final RustInference inference;

  RustMacros(final RustFileIndex index, final RustInference inference) {
    this.index = index;
    this.inference = inference;
  }

  /** The type of a macro invocation, or null. */
  TypeRef macro(final SyntaxNode macro, final RustInference.Site site) {
    final SyntaxNode path = RustTrees.child(macro, "simplePath");
    final List<SyntaxNode> segments = RustTrees.children(path, "simplePathSegment");
    if (segments.size() != SINGLE || index.macros.contains(RustTrees.text(segments.get(0)))) {
      return null;
    }
    final String name = RustTrees.text(segments.get(0));
    if (VEC.equals(name)) {
      return vector(macro, site);
    }
    return FORMATS.containsKey(name) ? RustTypes.named(FORMATS.get(name)) : null;
  }

  private TypeRef vector(final SyntaxNode macro, final RustInference.Site site) {
    final SyntaxNode tokens = RustTrees.child(macro, "delimTokenTree");
    final List<SyntaxNode> items =
        tokens == null ? List.of() : RustTrees.children(tokens, RustKinds.EXPRESSION);
    final TypeRef item = items.isEmpty() ? null : inference.type(items.get(0), site);
    return RustTypes.generic("Vec", List.of(RustOperands.orUnknown(item)));
  }
}
