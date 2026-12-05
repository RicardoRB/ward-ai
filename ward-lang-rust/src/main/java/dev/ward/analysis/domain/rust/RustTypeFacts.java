package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.LanguageFrontend;
import dev.ward.analysis.domain.port.ParseResult;
import dev.ward.analysis.domain.port.TypeFacts;
import dev.ward.analysis.domain.types.CallTarget;
import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.SpanFacts;
import dev.ward.analysis.domain.types.TypeRef;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.logging.Level;
import java.util.logging.Logger;

/**
 * The native type facts of Rust, with no process and no network. The owner chose this over a
 * rust-analyzer sidecar: Ward runs the same code in the JVM, in a native image and in tests, and a
 * fact it cannot state is absent instead of guessed. It resolves, inside one file, what the source
 * states: literals with a suffix, declared and initialized locals, parameters, {@code self}, fields
 * and methods of the structs and impls of the file, imports, the std prelude, and the std return
 * table of {@link RustStdBlocks}. Inference across files, traits, macros and crates is not done.
 *
 * <p>How a rule asks (see {@link RustTypes} for how a type is written):
 *
 * <ul>
 *   <li>{@link FactKind#TYPE} at the span of an {@code expression} node answers its type, for
 *       example {@code String} for {@code s.to_string()} and {@code &[u8]} for {@code
 *       s.as_bytes()}.
 *   <li>{@link FactKind#CALL} at the span of a method call or a call of a path answers a {@link
 *       CallTarget}: {@code declaringType} is the type the method was looked up on (the receiver
 *       with references removed, the type of the path for {@code Type::function}, {@code <fn>} for
 *       a free function of the file), {@code name} the method, {@code returnType} the result or
 *       null, {@code isStatic} true for {@code Type::function}. A call target is answered whenever
 *       the receiver type is known, even if the return type is not.
 *   <li>Every other kind is unknown. A rule declares {@code needs()} with the node kind {@code
 *       expression} and kinds {@code TYPE} and {@code CALL}; {@link RustMethodCalls} lists the
 *       method calls of a tree for it.
 * </ul>
 */
public final class RustTypeFacts implements TypeFacts {
  private static final Logger LOGGER = Logger.getLogger(RustTypeFacts.class.getName());

  private final LanguageFrontend parser;

  /** Creates the facts over the parser that every language shares. */
  public RustTypeFacts(final LanguageFrontend parser) {
    this.parser = parser;
  }

  @Override
  public UnitTypeFacts factsOf(
      final SourceUnit unit,
      final List<Span> spans,
      final Set<FactKind> kinds
  ) {
    final ParseResult parsed = parser.parse(unit);
    if (!parsed.diagnostics().isEmpty()) {
      LOGGER.fine("event=rust-type-facts skipped=syntax-errors");
      return UnitTypeFacts.none();
    }
    final RustFileIndex index = new RustFileIndex(parsed.tree());
    final RustInference inference = new RustInference(index);
    final Map<Span, Entry> expressions = new HashMap<>();
    collect(parsed.tree(), new RustInference.Site(null, null), inference, expressions);
    final Map<String, SpanFacts> facts = new HashMap<>();
    for (final Span span : spans) {
      final Entry entry = expressions.get(span);
      final SpanFacts known = entry == null ? null : facts(entry, kinds, inference);
      if (known != null) {
        facts.put(UnitTypeFacts.key(span), known);
      }
    }
    if (LOGGER.isLoggable(Level.FINE)) {
      LOGGER.fine("event=rust-type-facts asked=" + spans.size() + " answered=" + facts.size());
    }
    return new UnitTypeFacts(facts);
  }

  private record Entry(SyntaxNode node, RustInference.Site site) {}

  private static void collect(
      final SyntaxNode node,
      final RustInference.Site site,
      final RustInference inference,
      final Map<Span,
      Entry> into
  ) {
    RustInference.Site here = site;
    if (RustTypeNames.isImpl(node)) {
      final SyntaxNode written = RustTrees.child(node, "type_");
      here = new RustInference.Site(
          site.function(),
          written == null ? null : inference.reader().known(written, null).orElse(null)
      );
    } else if (RustKinds.FUNCTION.equals(node.kind())) {
      here = new RustInference.Site(node, site.self());
    } else if (RustKinds.EXPRESSION.equals(node.kind())) {
      into.put(node.span(), new Entry(node, site));
    }
    for (final SyntaxNode child : node.children()) {
      collect(child, here, inference, into);
    }
  }

  private static SpanFacts facts(
      final Entry entry,
      final Set<FactKind> kinds,
      final RustInference inference
  ) {
    final TypeRef type =
        kinds.contains(FactKind.TYPE) ? inference.type(entry.node(), entry.site()) : null;
    final CallTarget call =
        kinds.contains(FactKind.CALL)
            ? RustCallTargets.of(entry.node(), entry.site(), inference.calls())
            : null;
    if (type == null && call == null) {
      return null;
    }
    return new SpanFacts(type, null, call, List.of(), List.of(), List.of(), List.of(), null, null);
  }
}
