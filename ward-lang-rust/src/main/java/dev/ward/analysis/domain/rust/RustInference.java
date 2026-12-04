package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * The type of a Rust expression, from what the source states: literals with a suffix, declared and
 * initialized locals, fields and methods of the file's own types, and the std table. An expression
 * whose type needs inference, a trait, another file or a crate has no type (null), and so has
 * everything built from it.
 */
final class RustInference {
  private static final Set<String> ARITHMETIC =
      Set.of("'*'", "'/'", "'%'", "'+'", "'-'", "'&'", "'^'", "'|'", "shl", "shr");
  private static final int SINGLE = 1;
  private static final int PAIR = 2;

  private final RustFileIndex index;
  private final RustTypeReader reader;
  private final RustCalls calls;
  private final RustFields fields;
  private final RustShapes shapes;
  private final RustOperators operators;
  private final Map<Span, Optional<TypeRef>> memo = new HashMap<>();
  private final Map<Span, RustBindings> functions = new HashMap<>();

  RustInference(final RustFileIndex index) {
    this.index = index;
    this.reader = new RustTypeReader(index);
    this.calls = new RustCalls(index, reader, this);
    this.fields = new RustFields(index, reader);
    this.shapes = new RustShapes(this, reader);
    this.operators = new RustOperators(this, reader);
  }

  /** The function around an expression and the type that {@code Self} is there. */
  record Site(SyntaxNode function, TypeRef self) {}

  RustTypeReader reader() {
    return reader;
  }

  RustCalls calls() {
    return calls;
  }

  RustOperators operators() {
    return operators;
  }

  /** The type of the expression node, or null when it is unknown. */
  TypeRef type(final SyntaxNode expression, final Site site) {
    final Optional<TypeRef> known = memo.get(expression.span());
    if (known != null) {
      return known.orElse(null);
    }
    memo.put(expression.span(), Optional.empty());
    final TypeRef type = compute(expression, site);
    memo.put(expression.span(), Optional.ofNullable(type));
    return type;
  }

  /** The type of the items that iterating a value of type {@code iterable} yields, or null. */
  TypeRef itemOf(final TypeRef iterable) {
    if (iterable == null) {
      return null;
    }
    final Optional<TypeRef> iterator = RustStdTable.method(iterable, "into_iter", List.of());
    return iterator.flatMap(type -> RustTypes.argument(type, 0)).orElse(null);
  }

  /** Whether {@code name} is bound by a local of the function at the expression {@code at}. */
  boolean isBound(final String name, final SyntaxNode at, final Site site) {
    return bindings(site).lookup(name, at.span().startOffset()) != null;
  }

  private RustBindings bindings(final Site site) {
    return functions.computeIfAbsent(
        site.function().span(),
        key -> new RustBindings(site.function(), site, this)
    );
  }

  private TypeRef compute(final SyntaxNode e, final Site site) {
    final List<SyntaxNode> kids = e.children();
    final SyntaxNode first = kids.get(0);
    return switch (first.kind()) {
      case "literalExpression" -> RustLiterals.type(first);
      case "pathExpression" -> path(first, e, site);
      case "macroInvocation" -> calls.macro(first, site);
      case "structExpression" -> shapes.structure(first, site);
      case RustKinds.PAREN -> shapes.parenthesized(e, site);
      case RustKinds.BRACKET -> shapes.array(e, site);
      case RustKinds.RANGE, RustKinds.RANGE_TO -> operators.range(kids, site);
      case RustKinds.EXPRESSION -> postfix(kids, site);
      default -> shapes.prefix(kids, site);
    };
  }

  private TypeRef postfix(final List<SyntaxNode> kids, final Site site) {
    final String second = kids.get(1).kind();
    if (ARITHMETIC.contains(second)) {
      return operators.binary(kids, site);
    }
    return switch (second) {
      case RustKinds.DOT -> member(kids, site);
      case RustKinds.PAREN -> calls.call(kids, site);
      case RustKinds.BRACKET -> operators.index(kids, site);
      case RustKinds.RANGE, RustKinds.RANGE_TO -> operators.range(kids, site);
      default -> operators.suffix(kids, site);
    };
  }

  private TypeRef member(final List<SyntaxNode> kids, final Site site) {
    final SyntaxNode name = kids.get(2);
    return switch (name.kind()) {
      case RustKinds.PATH_EXPR_SEGMENT -> calls.method(kids, site);
      case RustKinds.IDENTIFIER -> fields.field(type(kids.get(0), site), RustTrees.name(name));
      case RustKinds.TUPLE_INDEX -> fields.field(type(kids.get(0), site), RustTrees.text(name));
      default -> null;
    };
  }

  private TypeRef path(final SyntaxNode path, final SyntaxNode e, final Site site) {
    final List<String> names = RustPaths.names(path);
    if (names.size() == SINGLE) {
      return variable(names.get(0), e, site);
    }
    return names.size() == PAIR ? RustLiterals.constant(names.get(0), names.get(1)) : null;
  }

  private TypeRef variable(final String name, final SyntaxNode e, final Site site) {
    if (site.function() != null) {
      final RustBindings.Binding binding = bindings(site).lookup(name, e.span().startOffset());
      if (binding != null) {
        return binding.type().get();
      }
    }
    final SyntaxNode written = index.constants.get(name);
    return written == null || index.isAmbiguous("const " + name)
        ? null
        : reader.known(written, null).orElse(null);
  }
}
