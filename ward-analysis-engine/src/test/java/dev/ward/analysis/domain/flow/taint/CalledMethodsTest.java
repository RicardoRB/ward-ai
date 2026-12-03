package dev.ward.analysis.domain.flow.taint;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.BasicBlock;
import dev.ward.analysis.domain.ir.ControlFlowGraph;
import dev.ward.analysis.domain.ir.FlowSite;
import dev.ward.analysis.domain.ir.FlowSiteKind;
import dev.ward.analysis.domain.ir.Span;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import org.junit.jupiter.api.Test;

class CalledMethodsTest {
  private static final int FEW = 10;
  private static final int SOME = 100;
  private static final int MANY = 200;
  private static final Span SPAN = new Span(1, 1, 1, 10, 0, 9);

  private static LocalMethod method(final String name, final String... calls) {
    final List<FlowSite> sites =
        java.util.Arrays.stream(calls)
            .map(
                call ->
                    new FlowSite(
                        FlowSiteKind.CALL,
                        call,
                        "",
                        Optional.empty(),
                        List.of(),
                        List.of(),
                        SPAN
                    )
            )
            .toList();
    final BasicBlock block = new BasicBlock(0, List.of(), List.of(), List.of(), sites);
    final ControlFlowGraph graph = new ControlFlowGraph(
        "p:Owner#" + name + "(0)",
        SPAN,
        List.of(block, new BasicBlock(1, List.of(), List.of(), List.of(), List.of())),
        0,
        1
    );
    return new LocalMethod(name, "p.Owner", 0, graph, true);
  }

  private static ExternalView viewOf(final LocalMethod... methods) {
    final ExternalView view = new ExternalView(new ExternalMethods());
    for (final LocalMethod method : methods) {
      view.add(method.graph(), method);
    }
    return view;
  }

  @Test
  void aMethodCalledByAReachedMethodIsReachedToo() {
    final LocalMethod first = method("first", "second");
    final LocalMethod second = method("second", "third");
    final LocalMethod third = method("third");
    final LocalMethod unused = method("unused");
    final ExternalView external = viewOf(first, second, third, unused);
    final ControlFlowGraph caller = method("caller", "first").graph();
    assertThat(CalledMethods.reachable(List.of(caller), external, SummaryMemo.disabled()).keySet())
        .containsExactlyInAnyOrder(first.key(), second.key(), third.key());
  }

  @Test
  void aCycleBetweenMethodsEnds() {
    final LocalMethod ping = method("ping", "pong");
    final LocalMethod pong = method("pong", "ping");
    final ControlFlowGraph caller = method("caller", "ping").graph();
    assertThat(
        CalledMethods.reachable(
            List.of(caller),
            viewOf(ping, pong),
            SummaryMemo.disabled()
        ).keySet()
    ).containsExactlyInAnyOrder(ping.key(), pong.key());
  }

  private static LocalMethod ownedMethod(final String owner, final String name) {
    final BasicBlock block = new BasicBlock(0, List.of(), List.of(), List.of(), List.of());
    final ControlFlowGraph graph = new ControlFlowGraph(
        "p:" + owner + "#" + name + "(0)",
        SPAN,
        List.of(block, new BasicBlock(1, List.of(), List.of(), List.of(), List.of())),
        0,
        1
    );
    return new LocalMethod(name, "p." + owner, 0, graph, true);
  }

  private static ControlFlowGraph callerOf(final String qualifier, final String name) {
    final FlowSite site =
        new FlowSite(
            FlowSiteKind.CALL,
            name,
            qualifier,
            Optional.empty(),
            List.of(),
            List.of(),
            SPAN
        );
    final BasicBlock block = new BasicBlock(0, List.of(), List.of(), List.of(), List.of(site));
    return new ControlFlowGraph(
        "p:Caller#go(0)",
        SPAN,
        List.of(block, new BasicBlock(1, List.of(), List.of(), List.of(), List.of())),
        0,
        1
    );
  }

  private static Map<String, LocalMethod> sameNameIn(final int owners) {
    final Map<String, LocalMethod> external = new java.util.HashMap<>();
    for (int owner = 0; owner < owners; owner++) {
      final LocalMethod method = ownedMethod("Type" + owner, "run");
      external.put(method.key(), method);
    }
    return external;
  }

  private static int dispatchedFor(final int owners) {
    final int[] dispatched = {0};
    CalledMethods.named(
        List.of(callerOf("p.Type3", "run")),
        sameNameIn(owners),
        graph -> {
          dispatched[0]++;
          return graph;
        }
    );
    return dispatched[0];
  }

  @Test
  void onlyTheMethodOfTheNamedOwnerIsKeptAmongManyThatShareTheName() {
    final Map<String, LocalMethod> kept =
        CalledMethods.named(List.of(callerOf("p.Type7", "run")), sameNameIn(50), graph -> graph);
    assertThat(kept.keySet()).containsExactly("p.Type7#run/0");
  }

  @Test
  void aCallOnAReceiverThatNamesNoOwnerKeepsNoMethod() {
    assertThat(
        CalledMethods.named(List.of(callerOf("service", "run")), sameNameIn(FEW), graph -> graph)
    ).isEmpty();
  }

  @Test
  void theWorkOfKeepingDoesNotGrowWithTheMethodsThatShareTheName() {
    assertThat(dispatchedFor(SOME)).isEqualTo(1);
    assertThat(dispatchedFor(MANY)).isEqualTo(dispatchedFor(SOME));
  }
}
