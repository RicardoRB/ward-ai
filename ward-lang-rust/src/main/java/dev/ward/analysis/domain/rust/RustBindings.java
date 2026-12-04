package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Supplier;

/**
 * The names a Rust function binds, with the region where each is visible. A parameter and a {@code
 * let} or {@code for} of a plain name have the type the source states or the initializer gives; a
 * name bound by any other pattern (a tuple, a {@code match} arm, {@code if let}, a closure
 * parameter) is bound with no type, so it hides an outer name of the same spelling without
 * claiming a type.
 */
final class RustBindings {
  private static final Set<String> SCOPES =
      Set.of("blockExpression", "matchArms", "closureExpression", "ifExpression", "loopExpression");
  private static final Set<String> WRAPPERS =
      Set.of("pattern", "patternNoTopAlt", "patternWithoutRange");
  private static final String IDENTIFIER_PATTERN = "identifierPattern";
  private static final String SELF = "self";
  private static final String TYPE = "type_";

  /** One binding: visible from offset {@code from}, inside the region {@code start..end}. */
  record Binding(String name, int from, int start, int end, Supplier<TypeRef> type) {}

  private final List<Binding> bindings = new ArrayList<>();
  private final RustInference inference;
  private final RustInference.Site site;

  RustBindings(
      final SyntaxNode function,
      final RustInference.Site site,
      final RustInference inference
  ) {
    this.inference = inference;
    this.site = site;
    final Span whole = function.span();
    for (final SyntaxNode parameters : RustTrees.children(function, "functionParameters")) {
      parameters.children().forEach(parameter -> parameter(parameter, whole));
    }
    function.children().forEach(child -> walk(child, whole));
  }

  /** The binding of {@code name} visible at {@code offset}, or null when there is none. */
  Binding lookup(final String name, final int offset) {
    Binding best = null;
    for (final Binding binding : bindings) {
      if (binding.name().equals(name) && binding.from() <= offset && binding.start() <= offset
          && offset < binding.end() && (best == null || binding.from() >= best.from())) {
        best = binding;
      }
    }
    return best;
  }

  private void parameter(final SyntaxNode parameter, final Span scope) {
    if ("selfParam".equals(parameter.kind())) {
      bind(SELF, scope.startOffset(), scope, selfType(parameter));
    } else if ("functionParam".equals(parameter.kind())) {
      final SyntaxNode pattern = RustTrees.find(parameter, "functionParamPattern");
      final SyntaxNode written = pattern == null ? null : RustTrees.child(pattern, TYPE);
      declare(
          pattern == null ? null : RustTrees.child(pattern, RustKinds.PATTERN),
          scope.startOffset(),
          scope,
          () -> inference.reader().known(written, site.self()).orElse(null)
      );
    }
  }

  private Supplier<TypeRef> selfType(final SyntaxNode parameter) {
    final SyntaxNode typed = RustTrees.child(parameter, "typedSelf");
    if (typed != null) {
      return () -> inference.reader().known(RustTrees.child(typed, TYPE), site.self()).orElse(null);
    }
    final SyntaxNode shorthand = RustTrees.child(parameter, "shorthandSelf");
    final boolean ref = shorthand != null && has(shorthand, "'&'");
    final boolean mutable = ref && has(shorthand, RustKinds.MUT);
    return () -> site.self() == null
        ? null
        : ref ? RustTypes.reference(site.self(), mutable) : site.self();
  }

  private static boolean has(final SyntaxNode node, final String token) {
    return node.children().stream().anyMatch(child -> RustTrees.isToken(child, token));
  }

  private void walk(final SyntaxNode node, final Span scope) {
    switch (node.kind()) {
      case "letStatement" -> let(node, scope);
      case "iteratorLoopExpression" -> loop(node);
      case IDENTIFIER_PATTERN -> {
        poison(node, scope);
        node.children().forEach(child -> walk(child, scope));
      }
      case "functionParameters", "function_" -> {}
      default -> {
        final Span inner = SCOPES.contains(node.kind()) ? node.span() : scope;
        node.children().forEach(child -> walk(child, inner));
      }
    }
  }

  private void let(final SyntaxNode let, final Span scope) {
    final SyntaxNode pattern = RustTrees.child(let, RustKinds.PATTERN_NO_ALT);
    final SyntaxNode written = RustTrees.child(let, TYPE);
    final SyntaxNode value = initializer(let);
    declare(
        pattern,
        let.span().endOffset(),
        scope,
        () -> written != null
            ? inference.reader().known(written, site.self()).orElse(null)
            : value == null ? null : inference.type(value, site)
    );
    others(let, pattern).forEach(child -> walk(child, scope));
  }

  private static List<SyntaxNode> others(final SyntaxNode node, final SyntaxNode pattern) {
    return node.children().stream().filter(
        child -> pattern == null || !child.span().equals(pattern.span())
            || !child.kind().equals(pattern.kind())
    ).toList();
  }

  private static SyntaxNode initializer(final SyntaxNode let) {
    final List<SyntaxNode> parts = let.children();
    for (int index = 0; index + 1 < parts.size(); index++) {
      if (RustTrees.isToken(parts.get(index), RustKinds.EQUALS)) {
        return RustKinds.EXPRESSION.equals(parts.get(index + 1).kind()) ? parts.get(
            index + 1
        ) : null;
      }
    }
    return null;
  }

  private void loop(final SyntaxNode loop) {
    final Span scope = loop.span();
    final SyntaxNode pattern = RustTrees.child(loop, RustKinds.PATTERN);
    final SyntaxNode source = RustTrees.child(loop, RustKinds.EXPRESSION);
    if (pattern != null && source != null) {
      declare(
          pattern,
          source.span().endOffset(),
          scope,
          () -> inference.itemOf(inference.type(source, site))
      );
    }
    others(loop, pattern).forEach(child -> walk(child, scope));
  }

  /** Binds the name of a plain pattern with {@code type}; any other pattern binds untyped names. */
  private void declare(
      final SyntaxNode pattern,
      final int from,
      final Span scope,
      final Supplier<TypeRef> type
  ) {
    SyntaxNode node = pattern;
    while (node != null && WRAPPERS.contains(node.kind()) && node.children().size() == 1) {
      node = node.children().get(0);
    }
    final SyntaxNode name =
        node != null && IDENTIFIER_PATTERN.equals(node.kind()) && !has(node, "'ref'")
            && !has(node, "'@'") ? RustTrees.child(node, RustKinds.IDENTIFIER) : null;
    if (name != null) {
      bind(RustTrees.name(name), from, scope, type);
    } else if (pattern != null) {
      RustTrees.all(pattern, IDENTIFIER_PATTERN).forEach(each -> poison(each, scope));
    }
  }

  private void poison(final SyntaxNode pattern, final Span scope) {
    final SyntaxNode name = RustTrees.child(pattern, RustKinds.IDENTIFIER);
    if (name != null) {
      bind(RustTrees.name(name), pattern.span().startOffset(), scope, () -> null);
    }
  }

  private void bind(
      final String name,
      final int from,
      final Span scope,
      final Supplier<TypeRef> type
  ) {
    bindings.add(new Binding(name, from, scope.startOffset(), scope.endOffset(), type));
  }
}
