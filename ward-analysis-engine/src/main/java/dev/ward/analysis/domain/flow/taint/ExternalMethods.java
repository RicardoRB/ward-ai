package dev.ward.analysis.domain.flow.taint;

import dev.ward.analysis.domain.ir.ControlFlowGraph;
import java.util.Queue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.logging.Level;
import java.util.logging.Logger;

/**
 * The methods of the other files that the files of a run reach, registered once per graph and
 * grouped by the {@code name/arity} key that a call looks up. A file does not copy them: it sees
 * the ones of its own closure through an {@link ExternalView}, which keeps the ordinals of its
 * members. Safe for the threads of one run; a method is added when its graph is first seen, so a
 * file that has registered its closure finds every member, and a method added later by another file
 * is not a member of it.
 */
final class ExternalMethods {
  private static final Logger LOG = Logger.getLogger(ExternalMethods.class.getName());

  private final ConcurrentMap<GraphIdentity, Integer> ordinals = new ConcurrentHashMap<>();
  private final ConcurrentMap<String, Queue<Entry>> byCall = new ConcurrentHashMap<>();
  private final AtomicInteger next = new AtomicInteger();

  /**
   * A registered method with the ordinal of its graph.
   *
   * @param ordinal the ordinal of the graph
   * @param method the method as another file sees it
   */
  record Entry(int ordinal, LocalMethod method) {}

  /**
   * Registers the method of a graph once, however many files reach it.
   *
   * @return the ordinal of the graph
   */
  int register(final ControlFlowGraph graph, final LocalMethod method) {
    return ordinals.computeIfAbsent(
        new GraphIdentity(graph),
        key -> {
          final int ordinal = next.getAndIncrement();
          byCall.computeIfAbsent(method.nameKey(), call -> new ConcurrentLinkedQueue<>())
              .add(new Entry(ordinal, method));
          if (LOG.isLoggable(Level.FINEST)) {
            LOG.log(Level.FINEST, "registered external method number {0}", ordinal);
          }
          return ordinal;
        }
    );
  }

  /** The registered methods that a call with this {@code name/arity} key can name. */
  Iterable<Entry> named(final String callKey) {
    return byCall.getOrDefault(callKey, new ConcurrentLinkedQueue<>());
  }

  /** The number of graphs registered, which is the number of method indexes built for the run. */
  int registered() {
    return next.get();
  }
}
