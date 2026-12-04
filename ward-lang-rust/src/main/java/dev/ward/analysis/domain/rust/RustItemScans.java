package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/** The item scans of {@link RustItemCheck} that read the items after a point or all of them. */
final class RustItemScans {
  private static final String VIS_ITEM = "visItem";
  private static final String MODULE = "module";
  private static final String OUTER = "outerAttribute";
  private static final String OPEN = "'{'";
  private static final String CFG_TEST = "#[cfg(test)]";

  private RustItemScans() {}

  static Optional<SyntaxNode> definition(final SyntaxNode item) {
    return item.children().stream()
        .filter(child -> VIS_ITEM.equals(child.kind()))
        .flatMap(child -> child.children().stream())
        .filter(child -> !"visibility".equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst();
  }

  static boolean cfgTest(final SyntaxNode item) {
    return item.children().stream()
        .anyMatch(child -> OUTER.equals(child.kind()) && CFG_TEST.equals(RustTrees.text(child)));
  }

  static void afterTests(final List<SyntaxNode> items, final List<Span> found) {
    for (int at = 0; at < items.size(); at++) {
      if (isTestModule(items.get(at))) {
        final List<SyntaxNode> after = items.subList(at + 1, items.size());
        final boolean modules = after.stream()
            .anyMatch(item -> definition(item).filter(d -> MODULE.equals(d.kind())).isPresent());
        if (!after.isEmpty() && !modules) {
          found.add(definition(items.get(at)).orElse(items.get(at)).span());
        }
        return;
      }
    }
  }

  private static boolean isTestModule(final SyntaxNode item) {
    return cfgTest(item) && definition(item)
        .filter(d -> MODULE.equals(d.kind()))
        .filter(d -> d.children().stream().anyMatch(child -> OPEN.equals(child.kind())))
        .isPresent();
  }

  static void multiple(
      final List<SyntaxNode> items,
      final boolean inTests,
      final List<Span> found
  ) {
    final Set<String> seen = new HashSet<>();
    for (final SyntaxNode item : items) {
      final Optional<SyntaxNode> inherent = definition(item)
          .filter(d -> "implementation".equals(d.kind()))
          .flatMap(
              d -> d.children().stream()
                  .filter(child -> "inherentImpl".equals(child.kind()))
                  .findFirst()
          );
      if (inherent.isPresent() && !seen.add(signature(inherent.get(), inTests || cfgTest(item)))) {
        found.add(definition(item).orElse(item).span());
      }
    }
  }

  private static String signature(final SyntaxNode impl, final boolean tests) {
    final StringBuilder out = new StringBuilder().append(tests);
    for (final SyntaxNode child : impl.children()) {
      if (List.of("genericParams", "type_", "whereClause").contains(child.kind())) {
        out.append('|').append(RustTrees.text(child));
      }
    }
    return out.toString();
  }
}
