package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rust.RustMethodCalls.MethodCall;
import java.util.Optional;
import java.util.Set;

/**
 * Reports {@code c.iter().count()} and {@code c.iter_mut().count()} where {@code c} is a std
 * collection that has {@code len}: a slice, array or {@code Vec} (also behind a reference), or a
 * {@code VecDeque}, map, set or {@code BinaryHeap} held as a value, which is what Clippy reports. A
 * receiver of a type the source does not state is left alone.
 */
public final class RustIterCountCheck extends RustTypesCheck {
  private static final Set<String> SEQUENCES = Set.of(RustTypes.SLICE, RustTypes.ARRAY, "Vec");
  private static final Set<String> OTHERS =
      Set.of("VecDeque", "HashMap", "BTreeMap", "HashSet", "BTreeSet", "BinaryHeap");

  /** Creates the check with the message of each finding. */
  public RustIterCountCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    final Optional<MethodCall> count = RustMethodCalls.of(node).filter(
        call -> RustCallShapes.plain(call, "count")
    );
    final Optional<MethodCall> iter = count.flatMap(
        call -> RustMethodCalls.of(call.receiver())
    ).filter(call -> RustCallShapes.plain(call, "iter") || RustCallShapes.plain(call, "iter_mut"));
    return iter.isPresent() && hasLen(iter.get().receiver(), facts) ? node.span() : null;
  }

  /** A sequence may be behind a reference; any other collection must be the value itself. */
  private static boolean hasLen(final SyntaxNode receiver, final Facts facts) {
    return facts.peeled(receiver).filter(type -> SEQUENCES.contains(type.name())).isPresent()
        || facts.type(receiver).filter(type -> OTHERS.contains(type.name())).isPresent();
  }
}
