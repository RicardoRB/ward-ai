package dev.ward.analysis.domain.flow.taint;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.BasicBlock;
import dev.ward.analysis.domain.ir.ControlFlowGraph;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What one file sees of the methods of other files that the run registered once. */
class ExternalViewTest {
  private static final String CALL = "get/0";

  /** The graph of {@code owner#get(0)}, a body that calls nothing. */
  static ControlFlowGraph getterOf(final String owner) {
    return new ControlFlowGraph(
        owner + "#get(0)",
        TaintFileSummaryTest.span(0),
        List.of(
            new BasicBlock(0, List.of(), List.of(), List.of(), List.of()),
            new BasicBlock(1, List.of(), List.of(), List.of(), List.of())
        ),
        0,
        1
    );
  }

  private static LocalMethod external(final ControlFlowGraph graph) {
    return LocalMethod.parse(graph).orElseThrow().asExternal();
  }

  private static void add(final ExternalView view, final ControlFlowGraph graph) {
    view.add(graph, external(graph));
  }

  private static List<String> keys(final ExternalView view) {
    return view.methods(CALL).stream().map(LocalMethod::key).toList();
  }

  @Test
  void aFileSeesOnlyTheMethodsOfItsOwnClosure() {
    final ExternalMethods registry = new ExternalMethods();
    final ControlFlowGraph first = getterOf("First");
    final ControlFlowGraph second = getterOf("Second");
    final ExternalView one = new ExternalView(registry);
    final ExternalView both = new ExternalView(registry);
    add(one, first);
    add(both, first);
    add(both, second);

    assertThat(keys(one)).containsExactly("First#get/0");
    assertThat(keys(both)).containsExactly("First#get/0", "Second#get/0");
    assertThat(registry.registered()).isEqualTo(2);
  }

  @Test
  void twoBodiesWithOneKeyInTheClosureAreLeftOutAsIndexingTheClosureWould() {
    final ExternalMethods registry = new ExternalMethods();
    final ControlFlowGraph first = getterOf("Same");
    final ControlFlowGraph twin = getterOf("Same");
    final ExternalView alone = new ExternalView(registry);
    final ExternalView together = new ExternalView(registry);
    add(alone, first);
    add(together, first);
    add(together, twin);

    assertThat(keys(alone)).containsExactly("Same#get/0");
    assertThat(keys(together)).isEmpty();
  }

  @Test
  void aGraphListedTwiceCountsTwiceLikeTheListOfTheClosureDid() {
    final ExternalView view = new ExternalView(new ExternalMethods());
    final ControlFlowGraph graph = getterOf("Once");
    add(view, graph);
    add(view, graph);

    assertThat(keys(view)).isEmpty();
  }

  @Test
  void aSimpleOwnerNameThatAnotherBodyOfTheClosureSharesIsNotBare() {
    final ExternalMethods registry = new ExternalMethods();
    final ControlFlowGraph left = getterOf("a.Name");
    final ControlFlowGraph right = getterOf("b.Name");
    final ExternalView alone = new ExternalView(registry);
    final ExternalView together = new ExternalView(registry);
    add(alone, left);
    add(together, left);
    add(together, right);

    assertThat(alone.methods(CALL)).allMatch(LocalMethod::bare);
    assertThat(together.methods(CALL)).hasSize(2).noneMatch(LocalMethod::bare);
  }

  @Test
  void aMethodOfAnotherKeyIsNeverReadForTheCall() {
    final ExternalView view = new ExternalView(new ExternalMethods());
    add(view, getterOf("Only"));

    assertThat(view.methods("other/0")).isEmpty();
  }
}
