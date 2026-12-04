package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Map;

/** The methods and functions that the file itself declares, and what they return. */
final class RustLocalMethods {
  private final RustFileIndex index;
  private final RustTypeReader reader;

  RustLocalMethods(final RustFileIndex index, final RustTypeReader reader) {
    this.index = index;
    this.reader = reader;
  }

  /** Whether {@code name} is a struct or enum of this file that no std type or alias shadows. */
  boolean isLocal(final String name) {
    final RustFileIndex.LocalType type = index.types.get(name);
    return type != null && !RustStdTable.knows(name) && !index.isAmbiguous(name)
        && type.alias() == null;
  }

  /** The return type of method {@code name} of the local type {@code self}, or null. */
  TypeRef method(final TypeRef self, final String name) {
    final RustFileIndex.Function function = function(self.name(), name);
    if (function != null) {
      return returnOf(function);
    }
    if (index.methods.getOrDefault(self.name(), Map.of()).containsKey(name)) {
      return null;
    }
    return switch (name) {
      case "clone" -> cloneable(self.name()) ? self : null;
      case "to_string" -> RustTypes.named("String");
      default -> null;
    };
  }

  private boolean cloneable(final String name) {
    return index.types.get(name).cloneable() || index.cloneImpls.contains(name);
  }

  /** The function {@code name} of {@code owner}, or null when it is missing or ambiguous. */
  RustFileIndex.Function function(final String owner, final String name) {
    final RustFileIndex.Function found = index.methods.getOrDefault(owner, Map.of()).get(name);
    return found == null || index.isAmbiguous(owner + "::" + name) ? null : found;
  }

  /** The declared return type of {@code function}; {@code ()} when it declares none. */
  TypeRef returnOf(final RustFileIndex.Function function) {
    final SyntaxNode written = RustTrees.child(function.node(), "functionReturnType");
    if (written == null) {
      return RustTypes.generic(RustTypes.TUPLE, List.of());
    }
    final TypeRef owner = function.implType() == null
        ? null
        : reader.known(function.implType(), null).orElse(null);
    return reader.known(RustTrees.child(written, "type_"), owner).orElse(null);
  }
}
