package dev.ward.analysis.domain.flow.taint;

import dev.ward.analysis.domain.ir.ControlFlowGraph;

/**
 * A graph compared by identity, as the graphs of a run are lowered once and shared.
 *
 * @param graph the graph
 */
record GraphIdentity(ControlFlowGraph graph) {
  @Override
  public boolean equals(final Object other) {
    return other instanceof GraphIdentity identity && graph == identity.graph;
  }

  @Override
  public int hashCode() {
    return System.identityHashCode(graph);
  }
}
