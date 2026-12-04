package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.application.rule.TypeFactsRun;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.port.BuiltinNames;
import dev.ward.analysis.domain.rule.RuleCapability;
import dev.ward.analysis.domain.rule.RuleDefinition;
import dev.ward.analysis.domain.rust.RustControlFlow;
import dev.ward.analysis.domain.rust.RustScopeAnalysis;
import dev.ward.analysis.domain.rust.RustSuppression;
import dev.ward.analysis.domain.rust.RustTypeFacts;
import dev.ward.analysis.domain.scope.CachedScopes;
import dev.ward.analysis.domain.types.CachedTypeFacts;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** The frontends the fixture runner of this module gives the rule engine. */
final class RustFixtureFrontends {
  private static final String BUILTINS = "/dev/ward/analysis/lang/rust/builtins/rust.txt";

  private RustFixtureFrontends() {}

  /** The Rust frontend, with the native type facts for a rule that needs types. */
  static List<FrontendSupport> forRule(final RuleDefinition rule) {
    final AntlrLanguageFrontend parser = new AntlrLanguageFrontend();
    final List<FrontendSupport> frontends =
        List.of(
            new FrontendSupport(
                AnalysisLanguage.RUST,
                parser,
                Set.of(
                    RuleCapability.SYNTAX,
                    RuleCapability.CFG,
                    RuleCapability.DATAFLOW,
                    RuleCapability.TAINT,
                    RuleCapability.SCOPES
                ),
                new RustControlFlow(),
                new CachedScopes(new RustScopeAnalysis(builtins()))
            )
                .withSuppression(new RustSuppression())
        );
    if (rule.capability() != RuleCapability.TYPES) {
      return frontends;
    }
    final CachedTypeFacts facts = new CachedTypeFacts(new RustTypeFacts(parser), "");
    return new TypeFactsRun(Map.of(AnalysisLanguage.RUST, facts)).withTypes(frontends);
  }

  private static BuiltinNames builtins() {
    try (InputStream stream = RustFixtureFrontends.class.getResourceAsStream(BUILTINS)) {
      final Set<String> names =
          Set.copyOf(
              List.of(new String(stream.readAllBytes(), StandardCharsets.UTF_8).split("\\R"))
          );
      return environments -> names;
    } catch (final IOException exception) {
      throw new UncheckedIOException(exception);
    }
  }
}
