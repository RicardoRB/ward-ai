package dev.ward.infrastructure.rule.catalog;

import dev.ward.analysis.application.rule.FrontendSupport;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.AnalysisFailedException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.logging.Level;
import java.util.logging.Logger;

/** The text of every syntax node of a fixture, as the node checks read it. */
final class RegexNodeTexts {
  private static final Logger LOG = Logger.getLogger(RegexNodeTexts.class.getName());
  private static final String COMMENT = "comment";
  private static final String TEXT = "text";
  private static final String TSX = ".tsx";

  private RegexNodeTexts() {}

  /**
   * Adds to {@code texts} the leaves joined without separator and joined by a space, for every
   * node of {@code source}; adds nothing when the rule prefix names no language or no frontend
   * parses the fixture.
   */
  static void addTo(
      final Set<String> texts,
      final String prefix,
      final Path fixture,
      final String source,
      final List<FrontendSupport> frontends
  ) {
    final Optional<AnalysisLanguage> language =
        Arrays.stream(AnalysisLanguage.values())
            .filter(candidate -> candidate.name().equalsIgnoreCase(prefix))
            .findFirst();
    final Optional<FrontendSupport> frontend =
        language.flatMap(
            wanted -> frontends.stream().filter(support -> support.language() == wanted).findFirst()
        );
    if (frontend.isEmpty()) {
      return;
    }
    final String name = fixture.getFileName().toString();
    final String extension = name.substring(name.lastIndexOf('.'));
    final String unitName = TSX.equals(extension) ? "fixture.tsx" : "fixture" + extension;
    try {
      walk(
          frontend.get().frontend().parse(new SourceUnit(unitName, language.get(), source)).tree(),
          texts
      );
    } catch (final AnalysisFailedException unparsable) {
      LOG.log(Level.FINE, "fixture {0} does not parse", name);
    }
  }

  private static void walk(final SyntaxNode node, final Set<String> texts) {
    final List<String> leaves = new ArrayList<>();
    leaves(node, leaves);
    texts.add(String.join("", leaves));
    texts.add(String.join(" ", leaves));
    node.children().forEach(child -> walk(child, texts));
  }

  private static void leaves(final SyntaxNode node, final List<String> out) {
    if (node.children().isEmpty()) {
      final String text = node.fields().get(TEXT);
      if (text != null && !COMMENT.equals(node.kind())) {
        out.add(text);
      }
      return;
    }
    node.children().forEach(child -> leaves(child, out));
  }
}
