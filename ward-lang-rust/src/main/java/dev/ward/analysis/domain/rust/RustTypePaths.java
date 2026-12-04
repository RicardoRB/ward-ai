package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * Resolves the name of a written type, from what the file imports and defines and what the prelude
 * brings. A name that does not resolve is unknown.
 */
final class RustTypePaths {
  private static final Set<String> PRELUDE = Set.of("String", "Vec", "Option", "Result", "Box");
  private static final Set<String> STD_ROOTS = Set.of("std", "core", "alloc");
  private static final Set<String> LOCAL_ROOTS = Set.of("crate", "self", "super");
  private static final int MAX_ALIAS_DEPTH = 4;
  private static final int SINGLE = 1;
  private static final int RESULT_ARGS = 2;
  private static final String RESULT = "Result";
  private static final String SELF = "Self";

  private final RustFileIndex index;
  private final RustTypeReader reader;

  RustTypePaths(final RustFileIndex index, final RustTypeReader reader) {
    this.index = index;
    this.reader = reader;
  }

  /** The name of a {@code typePathSegment} node. */
  static String segmentName(final SyntaxNode segment) {
    final SyntaxNode name = RustTrees.child(segment, "pathIdentSegment");
    return name == null ? "" : RustTrees.text(name);
  }

  /** Resolves the path {@code names} with its type {@code args}. */
  TypeRef resolve(
      final List<String> names,
      final List<TypeRef> args,
      final TypeRef self,
      final int depth
  ) {
    final String first = names.get(0);
    if (names.size() == SINGLE) {
      return single(first, args, self, depth);
    }
    final String imported = index.imports.get(first);
    final List<String> full = new ArrayList<>(names);
    if (imported != null) {
      full.set(0, imported);
    }
    return fromPath(String.join("::", full).split("::"), args);
  }

  private TypeRef single(
      final String name,
      final List<TypeRef> args,
      final TypeRef self,
      final int depth
  ) {
    if (SELF.equals(name)) {
      return self == null ? RustTypes.unknown() : self;
    }
    if (index.types.containsKey(name)) {
      return local(name, args, depth);
    }
    if (RustTypes.isPrimitiveName(name)) {
      return RustTypes.named(name);
    }
    final String imported = index.imports.get(name);
    if (imported != null) {
      return fromPath(imported.split("::"), args);
    }
    return PRELUDE.contains(name) ? std(name, args, name) : RustTypes.unknown();
  }

  private TypeRef local(final String name, final List<TypeRef> args, final int depth) {
    final RustFileIndex.LocalType type = index.types.get(name);
    if (index.isAmbiguous(name) || RustStdTable.knows(name)) {
      return RustTypes.unknown();
    }
    if (type.alias() != null) {
      return type.generics() == 0 && depth < MAX_ALIAS_DEPTH
          ? reader.read(type.alias(), null, depth + 1)
          : RustTypes.unknown();
    }
    final List<TypeRef> padded = new ArrayList<>(args);
    while (padded.size() < type.generics()) {
      padded.add(RustTypes.unknown());
    }
    return RustTypes.generic(name, padded.subList(0, Math.max(type.generics(), 0)));
  }

  private static TypeRef fromPath(final String[] segments, final List<TypeRef> args) {
    final String last = segments[segments.length - 1];
    if (STD_ROOTS.contains(segments[0])) {
      return std(last, args, segments);
    }
    if (LOCAL_ROOTS.contains(segments[0])) {
      return RustTypes.unknown();
    }
    return RustTypes.generic(String.join("::", segments), args);
  }

  /** A std type; {@code io::Result<T>} and {@code fmt::Result} have an error type of their own. */
  private static TypeRef std(
      final String name,
      final List<TypeRef> args,
      final String... segments
  ) {
    if (RustTypes.isPrimitiveName(name)) {
      return RustTypes.named(name);
    }
    final boolean aliased = RESULT.equals(name) && segments.length > SINGLE
        && !"result".equals(segments[segments.length - RESULT_ARGS]);
    if (!aliased) {
      return RustTypes.generic(name, args);
    }
    final List<TypeRef> padded = new ArrayList<>(args);
    if (padded.isEmpty()) {
      padded.add(RustTypes.generic(RustTypes.TUPLE, List.of()));
    }
    padded.add(RustTypes.unknown());
    return RustTypes.generic(name, padded.subList(0, RESULT_ARGS));
  }
}
