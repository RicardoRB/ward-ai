package dev.ward.analysis.domain.node;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.scope.BindingFlag;
import dev.ward.analysis.domain.scope.BindingKind;
import dev.ward.analysis.domain.scope.ScopeKind;
import java.util.List;
import java.util.Set;

/** Reads the type references of TypeScript and declares its type parameters. */
final class NodeScopeTypeRefs {
  private static final int NO_SCOPE = -1;
  private static final String TYPE_PARAMETER = "typeParameter";

  private static final String TYPE_QUERY = "typeQuery";

  private static final String TYPE_NAME = "typeName";
  private static final String PREDEFINED = "predefinedType";
  private static final String TYPE_PARAMETERS = "typeParameters";
  private static final String INFER = "inferType";
  private static final String CONDITIONAL = "conditionalType";
  private static final String MAPPED = "mappedType";
  private static final Set<String> SIGNATURES =
      Set.of("callSignature", "constructSignature", "functionType", "constructorType");

  private static final Set<String> PARAMETER_KINDS =
      Set.of("requiredParameter", "optionalParameter", "restParameter");

  /** Reads the type names, which the walk also dispatches to. */
  final NodeScopeTypeReads reads;

  private final NodeScopeExpressions walk;

  /** The scope of the innermost conditional type being read, or {@link #NO_SCOPE} outside one. */
  private int conditionalScope = NO_SCOPE;

  NodeScopeTypeRefs(final NodeScopeExpressions walk) {
    this.walk = walk;
    this.reads = new NodeScopeTypeReads(walk);
  }

  /** Reads the type references under a type position, declaring and visiting nothing else. */
  void types(final SyntaxNode node) {
    if (TYPE_NAME.equals(node.kind())) {
      reads.typeName(node);
    } else if (TYPE_QUERY.equals(node.kind())) {
      reads.typeQuery(node);
    } else if (PREDEFINED.equals(node.kind())) {
      reads.predefinedType(node);
    } else if (SIGNATURES.contains(node.kind())) {
      signature(node);
    } else if (INFER.equals(node.kind())) {
      declareInferred(node);
    } else if (CONDITIONAL.equals(node.kind())) {
      conditional(node);
    } else if (MAPPED.equals(node.kind())) {
      mapped(node);
    } else if (!TYPE_PARAMETERS.equals(node.kind())) {
      node.children().forEach(this::types);
    }
  }

  /**
   * {@code infer X} declares the type variable {@code X} for the true branch of its condition, even
   * when the clause sits inside a function type of the {@code extends} clause.
   */
  private void declareInferred(final SyntaxNode node) {
    NodeLeaves.of(node).stream()
        .filter(NodeScopeNames::isName)
        .filter(leaf -> !"infer".equals(NodeFlowSyntax.text(leaf)))
        .findFirst()
        .ifPresent(
            name ->
                walk.builder.declareIn(
                    conditionalScope == NO_SCOPE ? walk.builder.current() : conditionalScope,
                    NodeFlowSyntax.text(name),
                    BindingKind.TYPE,
                    name.span(),
                    Set.of(BindingFlag.TYPE_ONLY)
                )
        );
  }

  /** A conditional type owns the variables its {@code infer} clauses declare. */
  private void conditional(final SyntaxNode node) {
    final int outer = conditionalScope;
    conditionalScope = walk.builder.open(ScopeKind.FUNCTION, node.span());
    node.children().forEach(this::types);
    conditionalScope = outer;
    walk.builder.close();
  }

  /** {@code [K in keyof T]}: a mapped type declares the key variable for its own members. */
  private void mapped(final SyntaxNode node) {
    walk.builder.open(ScopeKind.FUNCTION, node.span());
    final SyntaxNode key =
        NodeFlowSyntax.parts(node).stream()
            .filter(part -> "identifier".equals(part.kind()))
            .findFirst()
            .map(NodeScopeNames::nameOf)
            .orElse(null);
    if (key != null) {
      walk.builder.declare(
          NodeFlowSyntax.text(key),
          BindingKind.TYPE,
          key.span(),
          Set.of(BindingFlag.TYPE_ONLY)
      );
    }
    node.children().forEach(this::types);
    walk.builder.close();
  }

  /**
   * A signature inside a type declares its own type parameters, which its types may name, and its
   * parameter names, which a type predicate such as {@code token is T} names as its subject.
   */
  private void signature(final SyntaxNode node) {
    walk.builder.open(ScopeKind.FUNCTION, node.span());
    final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
    typeParameters(parts);
    NodeFlowSyntax.allOf(parts, "parameterList").forEach(this::declareParameterNames);
    node.children().forEach(this::types);
    walk.builder.close();
  }

  /** Declares the plain parameter names of a {@code parameterList}, as type-only names. */
  private void declareParameterNames(final SyntaxNode list) {
    for (final SyntaxNode parameter : list.children()) {
      if (PARAMETER_KINDS.contains(parameter.kind())) {
        NodeLeaves.of(parameter).stream()
            .findFirst()
            .filter(NodeScopeNames::isName)
            .ifPresent(
                name ->
                    walk.builder.declare(
                        NodeFlowSyntax.text(name),
                        BindingKind.TYPE,
                        name.span(),
                        Set.of(BindingFlag.TYPE_ONLY)
                    )
            );
      } else {
        declareParameterNames(parameter);
      }
    }
  }

  /** Declares the type parameters among {@code parts} in the current scope. */
  void typeParameters(final List<SyntaxNode> parts) {
    for (final SyntaxNode list : NodeFlowSyntax.allOf(parts, "typeParameters")) {
      declareTypeParameters(list);
    }
  }

  /** Declares the type parameters of a {@code typeParameters} node in the current scope. */
  void declareTypeParameters(final SyntaxNode node) {
    if (TYPE_PARAMETER.equals(node.kind())) {
      final List<SyntaxNode> parts = NodeFlowSyntax.parts(node);
      final SyntaxNode name = NodeScopeNames.nameOf(parts.get(0));
      if (name != null) {
        walk.builder.declare(
            NodeFlowSyntax.text(name),
            BindingKind.TYPE,
            name.span(),
            Set.of(BindingFlag.TYPE_ONLY)
        );
      }
      parts.stream().skip(1).forEach(this::types);
    } else {
      node.children().forEach(this::declareTypeParameters);
    }
  }
}
