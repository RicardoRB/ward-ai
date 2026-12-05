package dev.ward.analysis.domain.flow.taint;

import dev.ward.analysis.domain.ir.ControlFlowGraph;
import java.util.ArrayList;
import java.util.BitSet;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The methods of other files that one file can reach: the members of its closure among the methods
 * of {@link ExternalMethods}. What it gives for a call is what indexing the closure by owner, name
 * and arity would give, see {@link LocalMethod#indexExternal}: a body that no call can tell apart
 * from another of the closure is left out, and one whose simple owner name another shares is not
 * bare. Both are decided among the methods of one {@code name/arity} key, so a call reads only those
 * and the closure is never indexed as a whole. A graph listed twice counts twice, as it did when
 * the closure was a list. One view belongs to one file and one thread.
 */
final class ExternalView {
  private final ExternalMethods registry;
  private final BitSet members = new BitSet();
  private final BitSet repeated = new BitSet();
  private final Map<String, List<LocalMethod>> resolved = new HashMap<>();

  ExternalView(final ExternalMethods registry) {
    this.registry = registry;
  }

  /** Adds the method of a graph of the closure. */
  void add(final ControlFlowGraph graph, final LocalMethod method) {
    final int ordinal = registry.register(graph, method);
    if (members.get(ordinal)) {
      repeated.set(ordinal);
    }
    members.set(ordinal);
  }

  /**
   * The methods that a call with this {@code name/arity} key can reach in the closure, in key order,
   * each with its bare flag.
   */
  List<LocalMethod> methods(final String callKey) {
    return resolved.computeIfAbsent(callKey, this::resolve);
  }

  private List<LocalMethod> resolve(final String callKey) {
    final List<LocalMethod> group = new ArrayList<>();
    for (final ExternalMethods.Entry entry : registry.named(callKey)) {
      if (members.get(entry.ordinal())) {
        group.add(entry.method());
        if (repeated.get(entry.ordinal())) {
          group.add(entry.method());
        }
      }
    }
    return LocalMethod.indexExternal(group).values().stream()
        .sorted(Comparator.comparing(LocalMethod::key))
        .toList();
  }
}
