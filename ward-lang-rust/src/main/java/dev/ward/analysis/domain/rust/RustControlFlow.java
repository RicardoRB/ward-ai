package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.ControlFlowGraph;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.ControlFlowLowering;
import dev.ward.analysis.domain.port.ControlFlowResult;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Lowers every function with a body of a Rust file into a control-flow graph named {@code
 * Owner#name(arity)}, so a call can reach it. The owner is the type of the {@code impl} or the name
 * of the trait, after the inline modules around it; a free function has none. The arity does not
 * count {@code self}. The variable accesses come from the file's scope analysis. A closure or {@code
 * async} block is also a body of its own, named {@code Owner#closure@offset(0)}: it runs when it is
 * called or polled, so its own locals follow its own flow, and in the body that holds it a name it
 * reads from outside is a capture.
 */
public final class RustControlFlow implements ControlFlowLowering {
  private static final String PATH_SEPARATOR = "::";
  private static final Set<String> OTHER_BODIES =
      Set.of(
          "function_",
          "structStruct",
          "tupleStruct",
          "enumeration",
          "union_",
          "trait_",
          "inherentImpl",
          "traitImpl"
      );

  @Override
  public ControlFlowResult lower(final SourceUnit unit, final SyntaxNode tree) {
    final UnitScopes scopes = new RustScopeAnalysis(environments -> Set.of()).analyze(unit, tree);
    final Collector collector =
        new Collector(
            scopes,
            RustWriteEnds.of(tree),
            neverFunctions(tree),
            RustBuildScripts.isBuildScript(unit.path())
        );
    collector.visit(tree, "");
    return new ControlFlowResult(collector.graphs, List.of());
  }

  /** The names of the functions of the file declared with the return type {@code !}. */
  private static Set<String> neverFunctions(final SyntaxNode tree) {
    final Set<String> names = new HashSet<>();
    for (final SyntaxNode function : RustTrees.all(tree, RustKinds.FUNCTION)) {
      final SyntaxNode result = RustTrees.child(function, "functionReturnType");
      final SyntaxNode name = RustTrees.child(function, RustKinds.IDENTIFIER);
      if (result != null && name != null && "->!".equals(RustTrees.text(result))) {
        names.add(RustTrees.name(name));
      }
    }
    return names;
  }

  /** Walks the tree once, lowering each body and keeping the owner in scope. */
  private static final class Collector {
    private final UnitScopes scopes;
    private final Map<Integer, Integer> writeEnds;
    private final Set<String> neverFunctions;
    private final boolean buildScript;
    private final List<ControlFlowGraph> graphs = new ArrayList<>();

    Collector(
        final UnitScopes scopes,
        final Map<Integer,
        Integer> writeEnds,
        final Set<String> neverFunctions,
        final boolean buildScript
    ) {
      this.buildScript = buildScript;
      this.scopes = scopes;
      this.writeEnds = writeEnds;
      this.neverFunctions = neverFunctions;
    }

    void visit(final SyntaxNode node, final String owner) {
      visit(node, owner, List.of());
    }

    private void visit(final SyntaxNode node, final String owner, final List<String> routes) {
      if (RustKinds.FUNCTION.equals(node.kind())) {
        lower(node, owner, routes);
      } else if (RustAccesses.DEFERRED.contains(node.kind())) {
        lowerDeferred(node, owner);
      }
      final String inner = ownerOf(node, owner);
      final List<String> marks = RustParameterSites.marks(node);
      final List<String> next = marks.isEmpty() ? routes : marks;
      final List<String> below = RustKinds.FUNCTION.equals(node.kind()) ? List.of() : next;
      node.children().forEach(child -> visit(child, inner, below));
    }

    private void lower(final SyntaxNode node, final String owner, final List<String> routes) {
      final SyntaxNode body = RustTrees.child(node, RustKinds.BLOCK);
      final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
      if (body == null || name == null) {
        return;
      }
      final SyntaxNode parameters = RustTrees.child(node, "functionParameters");
      final int arity =
          parameters == null ? 0 : RustTrees.children(parameters, "functionParam").size();
      final String graph =
          (owner.isEmpty() ? "" : owner + "#") + RustTrees.name(name) + "(" + arity + ")";
      final RustAccesses accesses =
          new RustAccesses(scopes, node.span(), nested(body), writeEnds);
      graphs.add(
          new RustBodyLowering(
              accesses,
              new RustFlowSites(RustReceivers.locals(parameters, body), buildScript),
              neverFunctions
          )
              .lower(
                  graph,
                  parameters == null
                      ? List.of()
                      : RustAccesses.parameters(scopes, parameters.span()),
                  parameters == null
                      ? List.of()
                      : RustParameterSites.of(node, parameters, routes, scopes),
                  body,
                  node.span()
              )
      );
    }

    private void lowerDeferred(final SyntaxNode node, final String owner) {
      final boolean async = "asyncBlockExpression".equals(node.kind());
      final SyntaxNode body =
          async
              ? RustTrees.child(node, RustKinds.BLOCK)
              : RustTrees.children(node, RustKinds.EXPRESSION).stream().reduce((a, b) -> b).orElse(
                  null
              );
      if (body == null) {
        return;
      }
      final SyntaxNode parameters = RustTrees.child(node, "closureParameters");
      final String graph =
          (owner.isEmpty() ? "" : owner + "#") + "closure@" + node.span().startOffset() + "(0)";
      final RustAccesses accesses =
          new RustAccesses(scopes, node.span(), nested(body), writeEnds);
      graphs.add(
          new RustBodyLowering(
              accesses,
              new RustFlowSites(RustReceivers.locals(parameters, body), buildScript),
              neverFunctions
          )
              .lowerDeferred(
                  graph,
                  parameters == null
                      ? List.of()
                      : RustAccesses.parameters(scopes, parameters.span()),
                  body,
                  node.span()
              )
      );
    }

    /** The spans of the functions and types inside a body, which are bodies of their own. */
    private static List<Span> nested(final SyntaxNode body) {
      final List<Span> found = new ArrayList<>();
      collectNested(body, found);
      return found;
    }

    private static void collectNested(final SyntaxNode node, final List<Span> found) {
      if (OTHER_BODIES.contains(node.kind())) {
        found.add(node.span());
      } else {
        node.children().forEach(child -> collectNested(child, found));
      }
    }

    private static String ownerOf(final SyntaxNode node, final String owner) {
      final String written = nameOf(node);
      if (written.isEmpty()) {
        return owner;
      }
      return owner.isEmpty() ? written : owner + PATH_SEPARATOR + written;
    }

    private static String nameOf(final SyntaxNode node) {
      return switch (node.kind()) {
        case "module", "trait_" -> identifier(node);
        case "inherentImpl" -> typeName(RustTrees.child(node, "type_"));
        case "traitImpl" -> typeName(
            RustTrees.children(node, "type_").stream().findFirst().orElse(null)
        );
        default -> "";
      };
    }

    private static String identifier(final SyntaxNode node) {
      final SyntaxNode name = RustTrees.child(node, RustKinds.IDENTIFIER);
      return name == null ? "" : RustTrees.name(name);
    }

    /** The first segment of a type path, without its generic arguments, or empty. */
    private static String typeName(final SyntaxNode type) {
      final SyntaxNode path = type == null ? null : RustTrees.find(type, "typePathSegment");
      return path == null ? "" : identifier(RustTrees.child(path, "pathIdentSegment"));
    }
  }
}
