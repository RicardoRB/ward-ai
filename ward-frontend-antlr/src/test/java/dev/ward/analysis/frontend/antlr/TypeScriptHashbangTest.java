package dev.ward.analysis.frontend.antlr;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.ParseResult;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/** A hashbang line starts a TypeScript unit of any extension, and nowhere else. */
class TypeScriptHashbangTest {
  private static final String HASHBANG = "#!/usr/bin/env node\n";

  @ParameterizedTest
  @ValueSource(strings = {"cli.ts", "cli.tsx", "cli.mts", "cli.cts"})
  void hashbangAtTheStartOfAnyTypeScriptUnitParses(final String path) {
    final ParseResult result = parse(path, HASHBANG + "export const answer = 42;\n");

    assertThat(result.diagnostics()).as(path).isEmpty();
    assertThat(kindsOf(result.tree())).contains("variableStatement");
  }

  @Test
  void hashbangAfterAnotherLineIsStillASyntaxError() {
    assertThat(parse("late.ts", "const a = 1;\n" + HASHBANG).diagnostics()).isNotEmpty();
    assertThat(parse("late.ts", "\n" + HASHBANG).diagnostics()).isNotEmpty();
  }

  private static ParseResult parse(final String path, final String text) {
    return new AntlrLanguageFrontend()
        .parse(new SourceUnit(path, AnalysisLanguage.TYPESCRIPT, text));
  }

  private static List<String> kindsOf(final SyntaxNode node) {
    return Stream.concat(
        Stream.of(node.kind()),
        node.children().stream().flatMap(child -> kindsOf(child).stream())
    )
        .toList();
  }
}
