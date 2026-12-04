package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.types.TypeRef;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * The return types of std methods and functions, read from {@link RustStdBlocks}. Methods of a
 * receiver are looked up on the receiver itself and then on what it dereferences to: a {@code Vec}
 * or an array to a slice, a {@code String} to {@code str}, a smart pointer or guard to its content.
 * The universal methods {@code clone}, {@code to_owned}, {@code to_string} and {@code cmp} are
 * answered by {@link RustStdUniversal} for receivers whose std implementation is known.
 */
final class RustStdTable {
  private static final Set<String> INTEGERS =
      Set.of(
          "i8",
          "i16",
          "i32",
          "i64",
          "i128",
          "isize",
          "u8",
          "u16",
          "u32",
          "u64",
          "u128",
          "usize"
      );
  private static final Set<String> FLOATS = Set.of("f32", "f64");
  private static final Set<String> POINTERS =
      Set.of(
          "Box",
          "Rc",
          "Arc",
          "Ref",
          "RefMut",
          "MutexGuard",
          "RwLockReadGuard",
          "RwLockWriteGuard",
          "Cow"
      );
  private static final Set<String> RANGES = Set.of("Range", "RangeInclusive", "RangeFrom");
  private static final String STRING = "String";
  private static final String PATH_BUF = "PathBuf";
  private static final Map<String, RustStdBlockParser.Block> BLOCKS = RustStdBlockParser.blocks();
  private static final Map<String, String> FUNCTIONS =
      RustStdBlockParser.pairs(RustStdBlocks.FUNCTIONS);

  private RustStdTable() {}

  /**
   * The return type of {@code receiver.name(args)}, where {@code receiver} is the receiver type as
   * the expression has it (references are looked through here). Empty when the table does not know.
   */
  static Optional<TypeRef> method(
      final TypeRef receiver,
      final String name,
      final List<TypeRef> args
  ) {
    final TypeRef self = RustTypes.peel(receiver);
    if (RustTypes.UNKNOWN.equals(self.name())) {
      return Optional.empty();
    }
    if ("into_iter".equals(name) && RustStdIteration.collectionItem(self) != null) {
      return Optional.of(RustStdIteration.intoIter(receiver, self));
    }
    return RustStdUniversal.answer(self, name, args).or(() -> lookup(self, name, args));
  }

  /** Whether {@code name} is a std type this table has methods or constructors for. */
  static boolean knows(final String name) {
    return BLOCKS.containsKey(name) || POINTERS.contains(name) || RustStdUniversal.isCloneKnown(
        name
    );
  }

  /** The return type of the std function {@code key} such as {@code Vec::new}, or empty. */
  static Optional<TypeRef> function(final String key, final List<TypeRef> args) {
    final String spec = FUNCTIONS.get(key);
    return spec == null
        ? Optional.empty()
        : known(RustTypeSpecs.instantiate(spec, RustTypes.unknown(), Map.of(), args));
  }

  private static Optional<TypeRef> lookup(
      final TypeRef self,
      final String name,
      final List<TypeRef> args
  ) {
    final RustStdBlockParser.Block block = BLOCKS.get(blockName(self));
    if (block != null && block.methods().containsKey(name)) {
      return known(
          RustTypeSpecs.instantiate(block.methods().get(name), self, varsOf(block, self), args)
      );
    }
    return dereferenced(self).flatMap(next -> lookup(next, name, args));
  }

  private static Optional<TypeRef> dereferenced(final TypeRef self) {
    final String name = self.name();
    if (POINTERS.contains(name)) {
      return RustTypes.argument(self, 0);
    }
    if ("Vec".equals(name) || RustTypes.ARRAY.equals(name)) {
      return Optional.of(RustTypes.generic(RustTypes.SLICE, argsOrUnknown(self)));
    }
    if (RANGES.contains(name)) {
      return RustTypes.argument(self, 0).map(
          item -> RustTypes.generic(RustTypes.ITERATOR, List.of(item))
      );
    }
    if (STRING.equals(name)) {
      return Optional.of(RustTypes.named("str"));
    }
    return PATH_BUF.equals(name) ? Optional.of(RustTypes.named("Path")) : Optional.empty();
  }

  private static List<TypeRef> argsOrUnknown(final TypeRef self) {
    return self.arguments().isEmpty() ? List.of(RustTypes.unknown()) : self.arguments();
  }

  private static String blockName(final TypeRef self) {
    if (INTEGERS.contains(self.name())) {
      return "int";
    }
    return FLOATS.contains(self.name()) ? "float" : self.name();
  }

  private static Map<String, TypeRef> varsOf(
      final RustStdBlockParser.Block block,
      final TypeRef self
  ) {
    final Map<String, TypeRef> vars = new HashMap<>();
    for (int index = 0; index < block.vars().size(); index++) {
      vars.put(
          block.vars().get(index),
          index < self.arguments().size() ? self.arguments().get(index) : RustTypes.unknown()
      );
    }
    return vars;
  }

  private static Optional<TypeRef> known(final TypeRef type) {
    return RustTypes.UNKNOWN.equals(type.name()) ? Optional.empty() : Optional.of(type);
  }
}
