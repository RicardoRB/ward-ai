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

  private OrderScript() {}

  static String run(final List<String> lines) {
    final List<AnalysisFinding> findings = new ArrayList<>();
    final Map<AnalysisFinding, Integer> index = new IdentityHashMap<>();
    for (final String line : lines) {
      final AnalysisFinding finding = finding(Words.limited(line, WORDS));
      index.put(finding, findings.size());
      findings.add(finding);
    }
    final List<AnalysisFinding> sorted =
        findings.stream().sorted(AnalysisFindingOrder.ORDER).toList();
    return "sorted "
        + indices(sorted, index)
        + "\ndistinct "
        + indices(AnalysisFindingOrder.sortedDistinct(findings), index)
        + "\n";
  }

  private static String indices(
      final List<AnalysisFinding> found,
      final Map<AnalysisFinding,
      Integer> index
  ) {
    return found.stream()
        .map(finding -> String.valueOf(index.get(finding)))
        .collect(Collectors.joining(" "));
  }

  private static AnalysisFinding finding(final Words w) {
    w.next();
    final String file = optional(w.next());
    final Integer line = number(w.next());
    final Integer column = number(w.next());
    final String rule = w.next();
    return new AnalysisFinding(
        rule,
        AnalysisSeverity.ERROR,
        w.next(),
        file,
        line,
        column,
        null,
        List.of(),
        null,
        List.of()
    );
  }

  private static String optional(final String word) {
    return NONE.equals(word) ? null : word;
  }

  private static Integer number(final String word) {
    return NONE.equals(word) ? null : Integer.valueOf(word);
  }
}
