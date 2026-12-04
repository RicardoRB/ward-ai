package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/** The lints about too many bool fields of a struct or bool parameters of a function. */
final class RustNameBools {
  private static final String BOOL = "bool";
  private static final String FUNCTION = "function_";
  private static final String IMPLEMENTATION = "implementation";
  private static final String TRAIT = "trait_";

  private RustNameBools() {}

  static void structBools(
      final SyntaxNode item,
      final SyntaxNode vis,
      final SyntaxNode definition,
      final int max,
      final List<Span> found
  ) {
    if (!"struct_".equals(definition.kind())) {
      return;
    }
    final List<SyntaxNode> fields = new ArrayList<>(RustTrees.all(definition, "structField"));
    fields.addAll(RustTrees.all(definition, "tupleField"));
    final boolean repr = item.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .anyMatch(attribute -> RustTrees.text(attribute).startsWith("#[repr"));
    if (fields.size() > max && bools(fields) > max && !repr) {
      found.add(vis.span());
    }
  }

  private static long bools(final List<SyntaxNode> nodes) {
    return nodes.stream()
        .map(node -> RustTrees.child(node, "type_"))
        .filter(type -> type != null && BOOL.equals(RustTrees.text(type)))
        .count();
  }

  static void paramBools(final SyntaxNode definition, final int max, final List<Span> found) {
    if (IMPLEMENTATION.equals(definition.kind())) {
      final boolean traitImpl = RustTrees.child(definition, "traitImpl") != null;
      if (!traitImpl) {
        for (final SyntaxNode function : RustTrees.all(definition, FUNCTION)) {
          checkFunction(function, max, found);
        }
      }
    } else if (FUNCTION.equals(definition.kind()) || TRAIT.equals(definition.kind())) {
      if (FUNCTION.equals(definition.kind())) {
        checkFunction(definition, max, found);
      } else {
        for (final SyntaxNode function : RustTrees.all(definition, FUNCTION)) {
          checkFunction(function, max, found);
        }
      }
    }
  }

  private static void checkFunction(
      final SyntaxNode function,
      final int max,
      final List<Span> found
  ) {
    final boolean foreign = RustTrees.text(
        RustTrees.child(function, "functionQualifiers")
    ).contains("extern");
    final List<SyntaxNode> params = RustNameSimpleLints.params(function);
    final SyntaxNode list = RustTrees.child(function, "functionParameters");
    final long self = list == null ? 0 : RustTrees.children(list, "selfParam").size();
    final long bools = params.stream()
        .map(param -> RustTrees.find(param, "type_"))
        .filter(type -> type != null && BOOL.equals(RustTrees.text(type)))
        .count();
    if (!foreign && params.size() + self > max && bools > max) {
      found.add(function.span());
    }
  }
}
