package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;

/** The lifetime parameters that an item declares, which the lifetime checks judge. */
final class RustLifetimeParams {
  private static final String GENERIC_PARAMS = "genericParams";
  private static final String GENERIC_PARAM = "genericParam";
  private static final String LIFETIME_PARAM = "lifetimeParam";
  private static final String QUOTE = "'";
  private static final Set<String> ITEMS =
      Set.of(
          RustKinds.FUNCTION,
          "inherentImpl",
          "traitImpl",
          "structStruct",
          "tupleStruct",
          "enumeration",
          "union_",
          "trait_",
          "typeAlias"
      );

  private RustLifetimeParams() {}

  /** Whether {@code node} is an item that has generic parameters. */
  static boolean isItem(final SyntaxNode node) {
    return ITEMS.contains(node.kind());
  }

  /** The declaring token of each lifetime parameter of {@code item}, in source order. */
  static List<SyntaxNode> declared(final SyntaxNode item) {
    final SyntaxNode generics = RustTrees.child(item, GENERIC_PARAMS);
    if (generics == null) {
      return List.of();
    }
    return RustTrees.children(generics, GENERIC_PARAM).stream()
        .map(param -> RustTrees.child(param, LIFETIME_PARAM))
        .filter(Objects::nonNull)
        .map(param -> RustLeaves.first(param, QUOTE))
        .flatMap(Optional::stream)
        .toList();
  }
}
