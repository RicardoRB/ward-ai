package dev.ward.analysis.domain.flow.taint;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.ControlFlowGraph;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What the files of one run share of the index of the methods they reach (#991). */
class SharedClosureIndexTest {
  private static final int CALLEE = 10;
  private static final int OTHERS = 30;
  private static final int FILES = 12;
  private static final int SHIFT = 7;

  /** The closure of every file: the getter that a caller names, a twin of it and many others. */
  private static List<ControlFlowGraph> closure() {
    final List<ControlFlowGraph> related = new ArrayList<>();
    related.add(TaintFileSummaryTest.getter("source", CALLEE));
    for (int owner = 0; owner < OTHERS; owner++) {
      related.add(ExternalViewTest.getterOf("Other" + owner));
    }
    return related;
  }

  private static String summaryOf(
      final int file,
      final List<ControlFlowGraph> related,
      final SummaryMemo memo
  ) {
    return TaintFileSummary.of(
        List.of(TaintFileSummaryTest.caller(file * SHIFT)),
        related,
        List.of(TaintFileSummaryTest.SPEC),
        memo
    );
  }

  @Test
  void theIndexOfTheClosureIsBuiltOncePerRunAndNotOncePerFile() {
    final SummaryMemo memo = SummaryMemo.shared();
    final List<ControlFlowGraph> related = closure();

    for (int file = 0; file < FILES; file++) {
      summaryOf(file, related, memo);
    }

    assertThat(memo.externals().registered()).isEqualTo(related.size());
  }

  @Test
  void doublingTheFilesOfTheRunRegistersNoMoreMethods() {
    final SummaryMemo memo = SummaryMemo.shared();
    final List<ControlFlowGraph> related = closure();
    for (int file = 0; file < FILES; file++) {
      summaryOf(file, related, memo);
    }
    final int afterFirst = memo.externals().registered();

    for (int file = FILES; file < 2 * FILES; file++) {
      summaryOf(file, related, memo);
    }

    assertThat(memo.externals().registered()).isEqualTo(afterFirst);
  }

  @Test
  void aDisabledMemoGivesEachFileItsOwnIndex() {
    final SummaryMemo memo = SummaryMemo.disabled();

    assertThat(memo.externals()).isNotSameAs(memo.externals());
  }

  @Test
  void aSharedRunGivesTheSameSummariesAndFindingsAsAColdOne() {
    final SummaryMemo memo = SummaryMemo.shared();
    final List<ControlFlowGraph> related = closure();

    for (int file = 0; file < FILES; file++) {
      final List<ControlFlowGraph> own = List.of(TaintFileSummaryTest.caller(file * SHIFT));
      assertThat(summaryOf(file, related, memo))
          .isEqualTo(summaryOf(file, related, SummaryMemo.disabled()))
          .startsWith("source ");
      assertThat(TaintFile.run(own, related, TaintFileSummaryTest.SPEC, memo))
          .isEqualTo(TaintFile.run(own, related, TaintFileSummaryTest.SPEC));
    }
  }

  @Test
  void twoFilesWithDifferentClosuresEachSeeOnlyTheirOwn() {
    final SummaryMemo memo = SummaryMemo.shared();
    final List<ControlFlowGraph> with = closure();
    final List<ControlFlowGraph> without = with.subList(1, with.size());

    assertThat(summaryOf(0, with, memo)).startsWith("source ");
    assertThat(summaryOf(0, without, memo))
        .doesNotContain("source ")
        .isEqualTo(summaryOf(0, without, SummaryMemo.disabled()));
    assertThat(summaryOf(0, with, memo)).startsWith("source ");
  }
}
