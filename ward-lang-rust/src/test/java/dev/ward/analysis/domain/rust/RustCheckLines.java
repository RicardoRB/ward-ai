package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import java.util.List;

/** The lines that a syntax check reports on a source, for the tests of the Rust checks. */
final class RustCheckLines {
  private RustCheckLines() {}

  /** The start line of each match of {@code check} on {@code source}, read as file {@code path}. */
  static List<Integer> lines(final RustSyntaxCheck check, final String path, final String source) {
    return check.matches(
        RustScopeFixtures.tree(source),
        null,
        new SourceUnit(path, AnalysisLanguage.RUST, source)
    ).stream().map(match -> match.span().startLine()).toList();
  }
}
