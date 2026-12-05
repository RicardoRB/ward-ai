package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;

/** The type of a field read {@code value.name} or {@code value.0}, for a struct of this file. */
final class RustFields {
  private final RustFileIndex index;
  private final RustTypeReader reader;

  RustFields(final RustFileIndex index, final RustTypeReader reader) {
    this.index = index;
    this.reader = reader;
  }

  /** The type of field {@code name} of {@code owner}, or null when it is unknown. */
  TypeRef field(final TypeRef owner, final String name) {
    if (owner == null) {
      return null;
    }
    final TypeRef self = RustTypes.peel(owner);
    if (RustTypes.TUPLE.equals(self.name())) {
      return tupleItem(self, name);
    }
    final RustFileIndex.LocalType local = index.types.get(self.name());
    if (local == null || index.isAmbiguous(self.name()) || local.alias() != null) {
      return null;
    }
    final SyntaxNode written = fieldNode(local, name);
    return written == null ? null : reader.known(written, self).orElse(null);
  }

  private static SyntaxNode fieldNode(final RustFileIndex.LocalType local, final String name) {
    if (local.fields().containsKey(name)) {
      return local.fields().get(name);
    }
    if (!isPosition(name)) {
      return null;
    }
    final int position = Integer.parseInt(name);
    return position < local.tupleFields().size() ? local.tupleFields().get(position) : null;
  }

  private static TypeRef tupleItem(final TypeRef tuple, final String name) {
    if (!isPosition(name)) {
      return null;
    }
    return RustTypes.argument(tuple, Integer.parseInt(name)).orElse(null);
  }

  private static boolean isPosition(final String name) {
    return !name.isEmpty() && name.chars().allMatch(Character::isDigit);
  }
}
