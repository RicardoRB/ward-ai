package dev.ward.analysis.domain.node;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.scope.BindingFlag;
import dev.ward.analysis.domain.scope.BindingKind;
import dev.ward.analysis.domain.scope.ScopeKind;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;

/** Handles functions, arrow functions and their parameters. */
final class NodeScopeFunctions {
  private static final Set<String> DECLARATIONS =
      Set.of("functionDeclaration", "generatorFunctionDeclaration");
  private static final Set<String> METHODS =
      Set.of(
          "methodDefinition",
          "generatorMethod",
          "constructorDeclaration",
          "getAccessor",
          "setAccessor"
      );
  private static final String DECLARE = "declare";
  private static final String SINGLE = "singleExpression";
  private static final String IDENTIFIER = "identifier";

  private final NodeScopeWalk walk;

  NodeScopeFunctions(final NodeScopeWalk walk) {
    this.walk = walk;
  }

  void functionLike(final SyntaxNode node) {
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    if (!hasBody(parts)) {
      bodyless(node);
      return;
    }
    final boolean declaration = DECLARATIONS.contains(node.kind()) && !walk.expressionFunction;
    walk.expressionFunction = false;
    final SyntaxNode name = NodeFlowSyntax.firstOf(parts, IDENTIFIER);
    if (declaration && name != null) {
      declareFunctionName(name);
    }
    walk.builder.open(isArrow(node, parts) ? ScopeKind.LAMBDA : ScopeKind.FUNCTION, node.span());
    if (!declaration && name != null && DECLARATIONS.contains(node.kind())) {
      walk.builder.declare(NodeFlowSyntax.text(name), BindingKind.FUNCTION, name.span(), Set.of());
    }
    walk.generic(node);
    walk.builder.close();
  }

  /**
   * A function or method without body. An overload signature owns its parameters, so they are not declared in
   * the enclosing scope; another wrapper is walked without a scope of its own.
   */
  private void bodyless(final SyntaxNode node) {
    final boolean signature = isMethodSignature(node)
        || DECLARATIONS.contains(node.kind()) && !walk.expressionFunction;
    walk.expressionFunction = "anonymousFunction".equals(node.kind());
    if (signature) {
      declareAmbient(node);
      walk.builder.open(ScopeKind.FUNCTION, node.span());
      walk.signature = true;
      walk.generic(node);
      walk.signature = false;
      walk.builder.close();
    } else {
      walk.generic(node);
    }
    walk.expressionFunction = false;
  }

  /** An ambient function has no body, so its name is declared at its signature, once. */
  private void declareAmbient(final SyntaxNode node) {
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    final SyntaxNode name = NodeFlowSyntax.firstOf(parts, IDENTIFIER);
    if (DECLARATIONS.contains(node.kind())
        && name != null
        && (walk.ambient > 0 || isDeclared(parts))
        && !walk.builder.declares(walk.builder.current(), NodeFlowSyntax.text(name))) {
      declareFunctionName(name);
    }
  }

  /** Whether the {@code declare} keyword is among {@code parts}. */
  static boolean isDeclared(final List<SyntaxNode> parts) {
    return parts.stream()
        .anyMatch(part -> part.children().isEmpty() && DECLARE.equals(NodeFlowSyntax.text(part)));
  }

  /** A method kind, or a class member with a call signature: {@code on(a: string): number;}. */
  private static boolean isMethodSignature(final SyntaxNode node) {
    return METHODS.contains(node.kind())
        || "propertyMemberDeclaration".equals(node.kind())
        && NodeFlowSyntax.firstOf(NodeFlowSyntax.parts(node), "callSignature") != null;
  }

  static boolean hasBody(final List<SyntaxNode> parts) {
    return NodeFlowSyntax.firstOf(parts, "functionBody") != null
        || NodeFlowSyntax.firstOf(parts, "arrowFunctionBody") != null;
  }

  static boolean isArrow(final SyntaxNode node, final List<SyntaxNode> parts) {
    return "arrowFunctionDeclaration".equals(node.kind())
        || NodeFlowSyntax.firstOf(parts, "arrowFunctionParameters") != null;
  }

  void declareFunctionName(final SyntaxNode name) {
    final Set<BindingFlag> flags = EnumSet.of(BindingFlag.HOISTED);
    if (walk.exporting && walk.builder.current() == UnitScopes.MODULE_ID) {
      flags.add(BindingFlag.EXPORTED);
    }
    final String text = NodeFlowSyntax.text(name);
    walk.builder.declare(text, BindingKind.FUNCTION, name.span(), flags);
  }

  void parameter(final SyntaxNode node) {
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    SyntaxNode pattern = null;
    final boolean property = parts.stream().anyMatch(NodeScopeFunctions::isPropertyModifier);
    for (final SyntaxNode part : parts) {
      if (pattern == null && isPatternHolder(part)) {
        pattern = part;
        walk.names.declare(
            part,
            walk.builder.current(),
            BindingKind.PARAMETER,
            parameterFlags(property),
            false
        );
      } else {
        walk.visit(part);
      }
    }
  }

  private Set<BindingFlag> parameterFlags(final boolean property) {
    if (walk.signature) {
      return Set.of(BindingFlag.TYPE_ONLY);
    }
    return property ? Set.of(BindingFlag.PARAMETER_PROPERTY) : Set.of();
  }

  private static boolean isPropertyModifier(final SyntaxNode part) {
    return "accessibilityModifier".equals(part.kind()) || "readonly".equals(
        NodeFlowSyntax.text(part)
    );
  }

  static boolean isPatternHolder(final SyntaxNode part) {
    return Set.of(
        "assignable",
        "identifierOrPattern",
        IDENTIFIER,
        "identifierName",
        SINGLE,
        "arrayLiteral",
        "objectLiteral",
        "bindingPattern"
    )
        .contains(part.kind());
  }

  void arrowParameters(final SyntaxNode node) {
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    if (NodeFlowSyntax.firstOf(parts, "formalParameterList") != null) {
      walk.generic(node);
      return;
    }
    parts.stream()
        .filter(part -> !"=>".equals(NodeFlowSyntax.text(part)))
        .forEach(
            part ->
                walk.names.declare(
                    part,
                    walk.builder.current(),
                    BindingKind.PARAMETER,
                    Set.of(),
                    false
                )
        );
  }
}
