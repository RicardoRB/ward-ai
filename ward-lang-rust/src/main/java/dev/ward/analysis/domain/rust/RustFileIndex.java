package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * What one Rust file declares, for {@link RustTypeFacts}: its imports, the structs, enums and
 * aliases it defines, the methods of its impls and the free functions, constants and macros. A
 * name declared twice (two modules, two impls) is ambiguous and answers nothing.
 */
final class RustFileIndex {
  private static final String IMPL_TYPE = "type_";
  private static final String STRUCT = "struct_";
  private static final String TYPE_ALIAS = "typeAlias";

  final Map<String, String> imports = new HashMap<>();
  final Map<String, LocalType> types = new HashMap<>();
  final Map<String, Map<String, Function>> methods = new HashMap<>();
  final Map<String, Function> functions = new HashMap<>();
  final Map<String, SyntaxNode> constants = new HashMap<>();
  final Set<String> macros = new HashSet<>();

  /** Method names that a trait or an impl for a type outside the file may add to any type. */
  final Set<String> blocked = new HashSet<>();
  final Set<String> cloneImpls = new HashSet<>();
  private final Set<String> ambiguous = new HashSet<>();

  RustFileIndex(final SyntaxNode root) {
    walk(root, false);
  }

  /** A struct, enum or alias of the file. */
  record LocalType(
      int generics,
      Map<String,
      SyntaxNode> fields,
      List<SyntaxNode> tupleFields,
      SyntaxNode alias,
      boolean cloneable
  ) {}

  /** A function with the type node of the impl that holds it, or null for a free function. */
  record Function(SyntaxNode node, SyntaxNode implType) {}

  boolean isAmbiguous(final String key) {
    return ambiguous.contains(key);
  }

  private void walk(final SyntaxNode node, final boolean derivesClone) {
    switch (node.kind()) {
      case "item" -> {
        final boolean clone = node.children().stream().anyMatch(RustDeclarations::derivesClone);
        node.children().forEach(child -> walk(child, clone));
        return;
      }
      case "useDeclaration" -> RustUseTrees.collect(RustUseTrees.treeOf(node), List.of(), imports);
      case STRUCT, "enumeration", TYPE_ALIAS -> declareType(node, derivesClone);
      case "constantItem", "staticItem" -> declareConstant(node);
      case "macroRulesDefinition" -> macros.add(RustDeclarations.nameOf(node));
      case "trait_" -> traitMethods(node);
      case "inherentImpl", "traitImpl" -> implementation(node);
      case "function_" -> declareFunction(
          functions,
          "fn " + RustDeclarations.nameOf(node),
          RustDeclarations.nameOf(node),
          new Function(node, null)
      );
      default -> {}
    }
    final boolean through = derivesClone && "visItem".equals(node.kind());
    node.children().forEach(child -> walk(child, through));
  }

  private void declareConstant(final SyntaxNode node) {
    final String name = RustDeclarations.nameOf(node);
    if (constants.putIfAbsent(name, RustTrees.child(node, IMPL_TYPE)) != null) {
      ambiguous.add("const " + name);
    }
  }

  private void declareType(final SyntaxNode node, final boolean derivesClone) {
    final SyntaxNode shape = STRUCT.equals(node.kind()) ? node.children().get(0) : node;
    final String name = RustDeclarations.nameOf(shape);
    final Map<String, SyntaxNode> fields = new HashMap<>();
    RustTrees.all(shape, "structField").forEach(
        field -> fields.put(RustDeclarations.nameOf(field), RustTrees.child(field, IMPL_TYPE))
    );
    final List<SyntaxNode> tuple =
        RustTrees.all(shape, "tupleField").stream().map(
            field -> RustTrees.child(field, IMPL_TYPE)
        ).toList();
    final SyntaxNode alias =
        TYPE_ALIAS.equals(node.kind()) ? RustTrees.child(node, IMPL_TYPE) : null;
    final LocalType type =
        new LocalType(RustDeclarations.generics(shape), fields, tuple, alias, derivesClone);
    if (types.putIfAbsent(name, type) != null) {
      ambiguous.add(name);
    }
  }

  private void traitMethods(final SyntaxNode trait) {
    RustTrees.all(trait, RustKinds.FUNCTION).forEach(
        function -> blocked.add(RustDeclarations.nameOf(function))
    );
  }

  private void implementation(final SyntaxNode impl) {
    final SyntaxNode selfType = RustTrees.child(impl, IMPL_TYPE);
    final String owner = RustTypeNames.implType(impl);
    final boolean traitImpl = "traitImpl".equals(impl.kind());
    if (traitImpl && "Clone".equals(RustDeclarations.traitName(impl))) {
      cloneImpls.add(owner);
    }
    final Map<String, Function> own = methods.computeIfAbsent(owner, key -> new HashMap<>());
    RustTrees.all(impl, RustKinds.FUNCTION).forEach(
        function -> {
          final String name = RustDeclarations.nameOf(function);
          if (traitImpl) {
            blocked.add(name);
          }
          declareFunction(own, owner + "::" + name, name, new Function(function, selfType));
        }
    );
  }

  private void declareFunction(
      final Map<String,
      Function> into,
      final String key,
      final String name,
      final Function function
  ) {
    if (into.putIfAbsent(name, function) != null) {
      ambiguous.add(key);
    }
  }
}
