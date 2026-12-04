package dev.ward.analysis.domain.golden;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.ir.AnalysisFindingOrder;
import dev.ward.analysis.domain.ir.AnalysisSeverity;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/** Orders the findings of one scenario like production code and lists the input indices. */
final class OrderScript {
  private static final String NONE = "-";
  private static final int WORDS = 6;
  private static final int MESSAGE_AT = 5;

  private OrderScript() {}

  static String run(final List<String> lines) {
    final List<AnalysisFinding> findings = new ArrayList<>();
    final Map<AnalysisFinding, Integer> index = new IdentityHashMap<>();
    for (final String line : lines) {
      final AnalysisFinding finding = finding(line.split(" ", WORDS));
      index.put(finding, findings.size());
      findings.add(finding);
    }
    final List<AnalysisFinding> sorted = findings.stream().sorted(
        AnalysisFindingOrder.ORDER
    ).toList();
    return "sorted " + indices(sorted, index) + "\n" + "distinct "
        + indices(AnalysisFindingOrder.sortedDistinct(findings), index) + "\n";
  }

  private static String indices(
      final List<AnalysisFinding> found,
      final Map<AnalysisFinding,
      Integer> index
  ) {
    return found.stream().map(finding -> String.valueOf(index.get(finding)))
        .collect(Collectors.joining(" "));
  }

  private static AnalysisFinding finding(final String... w) {
    return new AnalysisFinding(
        w[4],
        AnalysisSeverity.ERROR,
        w[MESSAGE_AT],
        NONE.equals(w[1]) ? null : w[1],
        NONE.equals(w[2]) ? null : Integer.valueOf(w[2]),
        NONE.equals(w[3]) ? null : Integer.valueOf(w[3]),
        null,
        List.of(),
        null,
        List.of()
    );
  }
}
