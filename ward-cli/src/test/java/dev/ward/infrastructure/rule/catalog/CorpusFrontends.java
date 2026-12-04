package dev.ward.infrastructure.rule.catalog;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.TypeFactsRun;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.rust.RustTypeFacts;
import dev.ward.analysis.domain.types.CachedTypeFacts;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.util.List;
import java.util.Map;

/**
 * The frontends of a corpus run. Rust gets its native type facts, so its {@code TYPES} rules run;
 * {@code -Dward.corpus.types=off} leaves them out, to measure what the resolver costs.
 */
final class CorpusFrontends {
  private CorpusFrontends() {}

  /** The frontends of the {@code ward} gate, with the type facts of {@code language} if it has any. */
  static List<FrontendSupport> of(final AnalysisLanguage language) {
    final List<FrontendSupport> base = new RuleFixtureRunner().frontends();
    if (language != AnalysisLanguage.RUST || "off".equals(
        System.getProperty("ward.corpus.types")
    )) {
      return base;
    }
    final CachedTypeFacts facts =
        new CachedTypeFacts(new RustTypeFacts(new AntlrLanguageFrontend()), "");
    return new TypeFactsRun(Map.of(AnalysisLanguage.RUST, facts)).withTypes(base);
  }
}
