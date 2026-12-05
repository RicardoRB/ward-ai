package dev.ward.domain.suppression.node;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.infrastructure.rule.catalog.CatalogRow;
import dev.ward.infrastructure.rule.catalog.RuleCatalogReader;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The mapping of {@link EslintRuleNames} is checked against the rule catalog: every ESLint,
 * typescript-eslint and angular-eslint counterpart of a row that Ward implements for JavaScript or
 * TypeScript maps to the id of the Ward rule that implements it. A row that Ward named differently
 * from its ESLint rule needs an entry in {@code EslintRuleNames.RENAMED}.
 */
class EslintRuleNamesCatalogTest {
  private static final String JAVASCRIPT = "javascript";
  private static final String TYPESCRIPT = "typescript";

  private final List<CatalogRow> rows = new RuleCatalogReader().load().rows();

  private List<String> misses(final String tool, final String prefix, final String language) {
    final List<String> misses = new ArrayList<>();
    for (final CatalogRow row : rows) {
      final String id = "ward:" + language + "/" + row.name();
      final boolean implemented = row.implementedIds().contains(id);
      for (final String name : row.counterparts().getOrDefault(tool, List.of())) {
        if (implemented && !EslintRuleNames.wardIds(prefix + name, language).contains(id)) {
          misses.add(prefix + name + " -> " + id);
        }
      }
    }
    return misses;
  }

  @Test
  void everyEslintCounterpartMapsToTheRuleThatImplementsItInBothLanguages() {
    assertThat(misses("eslint", "", JAVASCRIPT)).isEmpty();
    assertThat(misses("eslint", "", TYPESCRIPT)).isEmpty();
  }

  @Test
  void everyTypeScriptEslintCounterpartMapsToTheTypeScriptRule() {
    assertThat(misses("typescript-eslint", "@typescript-eslint/", TYPESCRIPT)).isEmpty();
  }

  @Test
  void everyAngularEslintCounterpartMapsToTheTypeScriptRule() {
    assertThat(misses("angular-eslint", "@angular-eslint/", TYPESCRIPT)).isEmpty();
  }

  @Test
  void aNameOfAnotherPluginOrAnInvalidNameHasNoRule() {
    assertThat(EslintRuleNames.wardIds("react/no-danger", TYPESCRIPT)).isEmpty();
    assertThat(EslintRuleNames.wardIds("@typescript-eslint/Bad_Name", TYPESCRIPT)).isEmpty();
  }

  @Test
  void aRenamedRuleMapsToBothItsNames() {
    assertThat(EslintRuleNames.wardIds("curly", JAVASCRIPT))
        .containsExactly("ward:javascript/curly", "ward:javascript/need-braces");
  }
}
