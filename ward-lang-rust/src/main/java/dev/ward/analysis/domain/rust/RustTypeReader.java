package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * Turns a written Rust type into a {@link TypeRef}, resolving its name from what the file imports,
 * defines and what the prelude brings. A name that cannot be resolved, a generic parameter, a trait
 * object and a closure type are unknown.
 */
final class RustTypeReader {
  private static final Set<String> WRAPPERS =
      Set.of("type_", "typeNoBounds", "traitObjectTypeOneBound", "traitBound");
  private static final String TYPE_PATH = "typePath";
  private static final String TYPE = "type_";
  private static final int SINGLE = 1;

  private final RustTypePaths paths;

  RustTypeReader(final RustFileIndex index) {
    this.paths = new RustTypePaths(index, this);
  }

  /** The type that the node states, or empty when it is unknown. */
  Optional<TypeRef> known(final SyntaxNode written, final TypeRef self) {
    if (written == null) {
      return Optional.empty();
    }
    final TypeRef type = read(written, self, 0);
    return RustTypes.UNKNOWN.equals(type.name()) ? Optional.empty() : Optional.of(type);
  }

  /** The type written by the {@code type_} node {@code written}; {@code self} is {@code Self}. */
  TypeRef read(final SyntaxNode written, final TypeRef self, final int depth) {
    SyntaxNode node = written;
    while (WRAPPERS.contains(node.kind()) && node.children().size() == SINGLE) {
      node = node.children().get(0);
    }
    return switch (node.kind()) {
      case TYPE_PATH -> path(node, self, depth);
      case "referenceType" -> reference(node, self, depth);
      case "sliceType" -> RustTypes.generic(RustTypes.SLICE, List.of(inner(node, self, depth)));
      case "arrayType" -> RustTypes.generic(RustTypes.ARRAY, List.of(inner(node, self, depth)));
      case "tupleType" -> RustTypes.generic(RustTypes.TUPLE, types(node, self, depth));
      case "implTraitTypeOneBound" -> impl(node, self, depth);
      default -> RustTypes.unknown();
    };
  }

  /** Resolves the path {@code names} with its type {@code args}. */
  TypeRef resolve(
      final List<String> names,
      final List<TypeRef> args,
      final TypeRef self,
      final int depth
  ) {
    return paths.resolve(names, args, self, depth);
  }

  private TypeRef inner(final SyntaxNode node, final TypeRef self, final int depth) {
    final SyntaxNode child = RustTrees.child(node, TYPE);
    return child == null ? RustTypes.unknown() : read(child, self, depth);
  }

  private List<TypeRef> types(final SyntaxNode node, final TypeRef self, final int depth) {
    return RustTrees.children(node, TYPE).stream().map(type -> read(type, self, depth)).toList();
  }

  private TypeRef reference(final SyntaxNode node, final TypeRef self, final int depth) {
    final SyntaxNode target = RustTrees.child(node, "typeNoBounds");
    if (target == null) {
      return RustTypes.unknown();
    }
    final TypeRef inner = read(target, self, depth);
    return RustTypes.UNKNOWN.equals(inner.name())
        ? inner
        : RustTypes.reference(
            inner,
            node.children().stream().anyMatch(child -> RustTrees.isToken(child, RustKinds.MUT))
        );
  }

  /** {@code impl Iterator<Item = X>} is an iterator of {@code X}; any other bound is unknown. */
  private TypeRef impl(final SyntaxNode node, final TypeRef self, final int depth) {
    final SyntaxNode path = RustTrees.find(node, TYPE_PATH);
    final SyntaxNode binding = path == null ? null : RustTrees.find(path, "genericArgsBinding");
    if (binding == null || !"Iterator".equals(lastName(path))) {
      return RustTypes.unknown();
    }
    final SyntaxNode item = RustTrees.child(binding, TYPE);
    return item == null
        ? RustTypes.unknown()
        : RustTypes.generic(RustTypes.ITERATOR, List.of(read(item, self, depth)));
  }

  private static String lastName(final SyntaxNode path) {
    final List<SyntaxNode> segments = RustTrees.children(path, "typePathSegment");
    return RustTypePaths.segmentName(segments.get(segments.size() - 1));
  }

  private TypeRef path(final SyntaxNode node, final TypeRef self, final int depth) {
    final List<SyntaxNode> segments = RustTrees.children(node, "typePathSegment");
    final List<String> names = segments.stream().map(RustTypePaths::segmentName).toList();
    final SyntaxNode last = segments.get(segments.size() - 1);
    if (RustTrees.child(last, "typePathFn") != null) {
      return RustTypes.unknown();
    }
    final SyntaxNode generic = RustTrees.child(last, RustKinds.GENERIC_ARGS);
    final List<TypeRef> args = new ArrayList<>();
    if (generic != null) {
      RustTrees.all(generic, TYPE).forEach(type -> args.add(read(type, self, depth)));
    }
    return resolve(names, List.copyOf(args), self, depth);
  }
}
