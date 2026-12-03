package dev.ward.analysis.frontend.antlr;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.format.FormatOptions;
import dev.ward.analysis.domain.format.FormatResult;
import dev.ward.analysis.domain.format.FormatSafety;
import dev.ward.analysis.domain.format.SourceFormatter;
import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.ParseResult;
import dev.ward.analysis.frontend.antlr.format.ecma.JavaScriptFormatSyntax;
import dev.ward.analysis.frontend.antlr.format.ecma.JavaScriptFormatter;
import dev.ward.analysis.frontend.antlr.format.ecma.TypeScriptFormatSyntax;
import dev.ward.analysis.frontend.antlr.format.ecma.TypeScriptFormatter;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

/** Every syntax fixture parses without errors and formats to a stable result. */
class EcmaSyntaxFixturesTest {
  private static final Path TYPESCRIPT = Path.of("src/test/resources/syntax/typescript");
  private static final Path JAVASCRIPT = Path.of("src/test/resources/syntax/javascript");

  /**
   * The node kinds each TypeScript fixture must produce. A construct the grammar only accepts by
   * accident, such as a misread {@code satisfies} as a variable name, leaves its kind out.
   */
  private static final Map<String, List<String>> TYPESCRIPT_KINDS =
      Map.ofEntries(
          Map.entry("accessor-field.ts", List.of("accessorModifier")),
          Map.entry("hashbang.ts", List.of("program", "variableStatement")),
          Map.entry(
              "declare-forms.ts",
              List.of("typeAliasDeclaration", "interfaceDeclaration", "enumDeclaration")
          ),
          Map.entry(
              "trailing-comma-parameters.ts",
              List.of("formalParameterList", "constructorDeclaration")
          ),
          Map.entry("class-modifiers.ts", List.of("overrideModifier", "propertyMemberBase")),
          Map.entry("definite-assignment.ts", List.of("variableDeclaration", "'!'")),
          Map.entry("generator-forms.ts", List.of("yieldStatement", "typeParameters")),
          Map.entry("generic-arrow.ts", List.of("arrowFunctionDeclaration", "typeParameters")),
          Map.entry("keyword-member-conditional.ts", List.of("'?.'", "singleExpression")),
          Map.entry("keyof-cast.ts", List.of("asExpression", "variableStatement")),
          Map.entry("keyword-variable-names.ts", List.of("variableStatement")),
          Map.entry("legacy-escapes.ts", List.of("StringLiteral")),
          Map.entry("logical-assignment.ts", List.of("assignmentOperator")),
          Map.entry(
              "mapped-types.ts",
              List.of("mappedType", "mappedTypeModifier", "mappedTypeOptional")
          ),
          Map.entry(
              "type-parameter-defaults.ts",
              List.of("constraint", "callSignature", "tupleElementType")
          ),
          Map.entry("bare-generic-call.ts", List.of("arguments", "typeArguments")),
          Map.entry("as-types.ts", List.of("asExpression", "tupleElementType")),
          Map.entry("call-in-arrow-block.ts", List.of("arrowFunctionBody", "functionBody")),
          Map.entry(
              "class-members-no-semicolon.ts",
              List.of("propertyMemberDeclaration", "indexMemberDeclaration", "getAccessor")
          ),
          Map.entry("contextual-keyword-names.ts", List.of("usingDeclaration", "inferType")),
          Map.entry("generic-call.ts", List.of("typeArguments", "arguments")),
          Map.entry("interface-members-newline.ts", List.of("typeMemberList", "propertySignatur")),
          Map.entry("template-nested-braces.ts", List.of("TemplateStringStartExpression")),
          Map.entry("type-assertion-cast.ts", List.of("typeArguments")),
          Map.entry("ambient-string-module.ts", List.of("namespaceDeclaration")),
          Map.entry("const-type-params.ts", List.of("constModifier")),
          Map.entry("declaration-file.ts", List.of("namespaceDeclaration", "tupleElementType")),
          Map.entry("decorators.ts", List.of("decorator")),
          Map.entry("enum.ts", List.of("enumDeclaration")),
          Map.entry("export-named.ts", List.of("exportAliasName")),
          Map.entry("export-type.ts", List.of("typeOnlyModifier")),
          Map.entry("import-attributes.ts", List.of("importAttributes")),
          Map.entry("import-meta.ts", List.of("importMetaExpression")),
          Map.entry("import-type.ts", List.of("typeOnlyModifier")),
          Map.entry("infer-extends.ts", List.of("inferType")),
          Map.entry("optional-chain-non-null.ts", List.of("'?.'", "'!'")),
          Map.entry("optional-call.ts", List.of("arguments")),
          Map.entry("cast-precedence.ts", List.of("asExpression", "namespaceName", "primaryType")),
          Map.entry("non-null-binary.ts", List.of("'!'", "propertyMemberDeclaration")),
          Map.entry(
              "arrow-block-keyword.ts",
              List.of("arrowFunctionBody", "ifStatement", "iterationStatement")
          ),
          Map.entry("private-names.ts", List.of("privateIdentifier")),
          Map.entry(
              "static-accessors.ts",
              List.of("getAccessor", "setAccessor", "propertyMemberBase")
          ),
          Map.entry("template-escapes.ts", List.of("TemplateStringEscapeAtom")),
          Map.entry(
              "catch-patterns.ts",
              List.of("catchProduction", "objectLiteral", "arrayLiteral")
          ),
          Map.entry(
              "class-extends-expression.ts",
              List.of("classExtendsClause", "typeReference", "singleExpression")
          ),
          Map.entry(
              "object-method-types.ts",
              List.of(
                  "generatorMethod",
                  "getAccessor",
                  "setAccessor",
                  "typeAnnotation",
                  "typeParameters"
              )
          ),
          Map.entry("readonly-operator.ts", List.of("readonlyType")),
          Map.entry("regex-v.ts", List.of("RegularExpressionLiteral")),
          Map.entry("satisfies.ts", List.of("satisfiesClause")),
          Map.entry("template-literal-types.ts", List.of("templateStringType")),
          Map.entry("type-alias.ts", List.of("typeAliasDeclaration")),
          Map.entry("type-only-specifiers.ts", List.of("typeOnlyModifier")),
          Map.entry("using.ts", List.of("usingDeclaration")),
          Map.entry("using-scopes.ts", List.of("usingDeclaration")),
          Map.entry("import-equals-forms.ts", List.of("importEqualsDeclaration")),
          Map.entry("export-assignment.ts", List.of("exportStatement")),
          Map.entry("variance.ts", List.of("varianceModifier")),
          Map.entry("type-parameters-trailing-comma.ts", List.of("typeParameterList")),
          Map.entry("type-predicates.ts", List.of("primaryType", "callSignature")),
          Map.entry(
              "type-predicate-leading-operator.ts",
              List.of("primaryType", "arrowFunctionDeclaration", "functionDeclaration")
          ),
          Map.entry(
              "type-arguments-on-values.ts",
              List.of("importType", "decoratorCallExpression")
          ),
          Map.entry("conditional-function-type.ts", List.of("conditionalType", "functionType")),
          Map.entry("empty-tuple-type.ts", List.of("tupleElementTypes", "typeParameters")),
          Map.entry("indexed-access-index-key.ts", List.of("indexSignature")),
          Map.entry("switch-case-identifier.ts", List.of("caseClause", "labelledStatement")),
          Map.entry("parameter-properties.ts", List.of("formalParameterArg", "decorator")),
          Map.entry("negative-literal-types.ts", List.of("predefinedType", "tupleElementTypes")),
          Map.entry(
              "bodyless-function-asi.ts",
              List.of("functionDeclaration", "namespaceDeclaration")
          )
      );

  /** The node kinds each JavaScript fixture must produce; see {@link #TYPESCRIPT_KINDS}. */
  private static final Map<String, List<String>> JAVASCRIPT_KINDS =
      Map.ofEntries(
          Map.entry("keyword-member-conditional.js", List.of("'?.'", "singleExpression")),
          Map.entry("accessor-field.js", List.of("accessorModifier")),
          Map.entry("legacy-escapes.js", List.of("StringLiteral")),
          Map.entry("logical-assignment.js", List.of("assignmentOperator")),
          Map.entry("decorators.js", List.of("decorator")),
          Map.entry(
              "trailing-comma-parameters.js",
              List.of("formalParameterList", "arrowFunctionParameters")
          ),
          Map.entry("export-named.js", List.of("exportAliasName")),
          Map.entry("import-attributes.js", List.of("importAttributes")),
          Map.entry("import-meta.js", List.of("importMetaExpression")),
          Map.entry("regex-v.js", List.of("RegularExpressionLiteral")),
          Map.entry("template-nested-braces.js", List.of("TemplateStringStartExpression")),
          Map.entry("private-names.js", List.of("privateIdentifier")),
          Map.entry("static-accessors.js", List.of("getter", "setter")),
          Map.entry("template-escapes.js", List.of("TemplateStringEscapeAtom")),
          Map.entry("using.js", List.of("usingDeclaration")),
          Map.entry("switch-case-identifier.js", List.of("caseClause", "labelledStatement")),
          Map.entry("decorated-export-class.js", List.of("decorator", "exportStatement"))
      );

  static List<Path> typeScriptFixtures() throws IOException {
    return fixtures(TYPESCRIPT);
  }

  static List<Path> javaScriptFixtures() throws IOException {
    return fixtures(JAVASCRIPT);
  }

  private static List<Path> fixtures(final Path root) throws IOException {
    try (Stream<Path> files = Files.list(root)) {
      return files.sorted().toList();
    }
  }

  @ParameterizedTest(name = "typescript {0}")
  @MethodSource("typeScriptFixtures")
  void typeScriptFixtureParsesAndFormatsStably(final Path fixture) throws IOException {
    assertParsesAndFormatsStably(
        AnalysisLanguage.TYPESCRIPT,
        new TypeScriptFormatter(),
        new FormatSafety(new TypeScriptFormatSyntax()),
        fixture,
        TYPESCRIPT_KINDS
    );
  }

  @ParameterizedTest(name = "javascript {0}")
  @MethodSource("javaScriptFixtures")
  void javaScriptFixtureParsesAndFormatsStably(final Path fixture) throws IOException {
    assertParsesAndFormatsStably(
        AnalysisLanguage.JAVASCRIPT,
        new JavaScriptFormatter(),
        new FormatSafety(new JavaScriptFormatSyntax()),
        fixture,
        JAVASCRIPT_KINDS
    );
  }

  @Test
  void everyFixtureDeclaresItsNodeKinds() throws IOException {
    assertThat(typeScriptFixtures().stream().map(path -> path.getFileName().toString()))
        .containsExactlyInAnyOrderElementsOf(TYPESCRIPT_KINDS.keySet());
    assertThat(javaScriptFixtures().stream().map(path -> path.getFileName().toString()))
        .containsExactlyInAnyOrderElementsOf(JAVASCRIPT_KINDS.keySet());
  }

  private static void assertParsesAndFormatsStably(
      final AnalysisLanguage language,
      final SourceFormatter formatter,
      final FormatSafety safety,
      final Path fixture,
      final Map<String,
      List<String>> kinds
  )
      throws IOException {
    final String text = Files.readString(fixture, StandardCharsets.UTF_8);
    final ParseResult parsed =
        new AntlrLanguageFrontend().parse(new SourceUnit("fixture", language, text));
    assertThat(parsed.diagnostics()).as("parse diagnostics").isEmpty();
    final List<String> kindsOfTree = new ArrayList<>();
    collectKinds(parsed.tree(), kindsOfTree);
    assertThat(kindsOfTree)
        .as("node kinds of %s", fixture.getFileName())
        .containsAll(kinds.get(fixture.getFileName().toString()));

    final FormatOptions options = FormatOptions.defaults(formatter.options());
    final FormatResult once = safety.formatSafely(formatter, options, text);
    assertThat(once).as("format result").isNotInstanceOf(FormatResult.Refused.class);
    final String formatted = textOf(once, text);
    assertThat(textOf(safety.formatSafely(formatter, options, formatted), formatted))
        .as("second format")
        .isEqualTo(formatted);
  }

  private static void collectKinds(final SyntaxNode node, final List<String> kinds) {
    kinds.add(node.kind());
    node.children().forEach(child -> collectKinds(child, kinds));
  }

  private static String textOf(final FormatResult result, final String fallback) {
    return result instanceof FormatResult.Formatted formatted ? formatted.text() : fallback;
  }
}
