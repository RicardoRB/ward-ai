package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;

/**
 * The names that one Rust function binds: how often each is bound by a pattern, and for a name
 * bound once by a simple {@code let} or a parameter, whether it is {@code mut}, its stated type and
 * its initial value.
 */
final class RustLoopBindings {
  private static final String LET_STATEMENT = "letStatement";
  private static final String PARAM = "functionParamPattern";

  private final Map<String, Integer> counts = new HashMap<>();
  private final Map<String, Binding> simple = new HashMap<>();

  /** What a name bound once is: {@code mut} or not, the type the source writes, and its value. */
  record Binding(boolean mutable, String type, SyntaxNode init) {}

  /** Reads the bindings at and below {@code function}, closures and nested blocks included. */
  RustLoopBindings(final SyntaxNode function) {
    collect(function);
  }

  /** How many patterns of the function bind {@code name}. */
  int count(final String name) {
    return counts.getOrDefault(name, 0);
  }

  /** The binding of {@code name} when one simple let or parameter binds it and nothing else. */
  Optional<Binding> only(final String name) {
    return count(name) == 1 ? Optional.ofNullable(simple.get(name)) : Optional.empty();
  }

  private void collect(final SyntaxNode node) {
    if (RustKinds.IDENTIFIER_PATTERN.equals(node.kind())) {
      final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
      if (name != null) {
        counts.merge(RustTrees.name(name), 1, Integer::sum);
      }
    } else if (LET_STATEMENT.equals(node.kind())) {
      RustLets.simple(node).ifPresent(
          let -> simple.put(let.name(), new Binding(let.mutable(), let.type(), let.init()))
      );
    } else if (PARAM.equals(node.kind())) {
      parameter(node);
    }
    node.children().forEach(this::collect);
  }

  private void parameter(final SyntaxNode param) {
    final SyntaxNode pattern = RustTrees.child(param, RustKinds.PATTERN);
    final SyntaxNode binding =
        pattern == null ? null : RustTrees.find(pattern, RustKinds.IDENTIFIER_PATTERN);
    final SyntaxNode name = binding == null ? null : RustTrees.child(binding, RustKinds.IDENTIFIER);
    if (name != null && RustTrees.text(binding).equals(RustTrees.text(pattern))) {
      simple.put(
          RustTrees.name(name),
          new Binding(
              RustTrees.child(binding, RustKinds.MUT) != null,
              RustTypeNames.declaredText(param),
              null
          )
      );
    }
  }
}
