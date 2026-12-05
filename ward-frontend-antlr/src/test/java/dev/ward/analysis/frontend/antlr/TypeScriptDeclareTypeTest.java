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

/** {@code declare type} is a type alias, and {@code type} stays a plain name in expressions. */
class TypeScriptDeclareTypeTest {
  @ParameterizedTest
  @ValueSource(
      strings = {
          "declare type X = 'a' | 'b';",
          "declare type X<T = unknown> = { v: T };",
          "declare type X =\n  // note\n  | 'a'\n  | 'b';",
          "export declare type X = string;",
          "declare type X = string",
      }
  )
  void declareTypeIsATypeAliasNotExpressions(final String source) {
    for (final String path : List.of("alias.ts", "alias.d.ts", "alias.tsx")) {
      final ParseResult result = parse(path, source + "\nexport const x: X = 'a' as X;\n");

      assertThat(result.diagnostics()).as("%s: %s", path, source).isEmpty();
      final List<String> kinds = kindsOf(result.tree());
      assertThat(kinds).as(source).contains("typeAliasDeclaration");
      assertThat(kinds.stream().filter("expressionStatement"::equals).count())
          .as("%s: %s", path, source)
          .isZero();
    }
  }

  @Test
  void typeStaysAnIdentifierInExpressions() {
    final ParseResult result = parse("name.ts", "const type = 1;\nexport const y = type + 1;\n");

    assertThat(result.diagnostics()).isEmpty();
    assertThat(kindsOf(result.tree())).doesNotContain("typeAliasDeclaration");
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
