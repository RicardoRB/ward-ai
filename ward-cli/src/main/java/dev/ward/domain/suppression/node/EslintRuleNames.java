package dev.ward.domain.suppression.node;

import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * Maps an ESLint rule name to the Ward rules that replace it. Ward names a rule after the ESLint
 * rule it follows, so a core rule {@code eqeqeq} is {@code ward:<language>/eqeqeq}, and a rule of
 * {@code @typescript-eslint} or {@code @angular-eslint} is a TypeScript rule of the same name. The
 * rules that Ward named after their Checkstyle or PMD counterpart are in {@link #RENAMED}; {@code
 * EslintRuleNamesCatalogTest} fails when the rule catalog lists a counterpart that this mapping
 * misses. A name of any other plugin has no Ward rule, so it suppresses nothing.
 */
final class EslintRuleNames {
  /** The ESLint rules that Ward implements under another name, by the Ward rule name. */
  static final Map<String, String> RENAMED =
      Map.ofEntries(
          Map.entry("curly", "need-braces"),
          Map.entry("no-shadow", "hidden-field"),
          Map.entry("no-magic-numbers", "magic-number"),
          Map.entry("default-case", "missing-switch-default"),
          Map.entry("no-unused-vars", "unused-local-variable"),
          Map.entry("complexity", "cyclomatic-complexity"),
          Map.entry("no-warning-comments", "todo-comment"),
          Map.entry("max-lines", "file-length"),
          Map.entry("max-len", "line-length"),
          Map.entry("max-lines-per-function", "method-length"),
          Map.entry("max-params", "parameter-number"),
          Map.entry("camelcase", "naming"),
          Map.entry("max-depth", "nesting-depth"),
          Map.entry("no-useless-assignment", "unused-assignment")
      );

  private static final String TYPESCRIPT = "typescript";
  private static final String TYPESCRIPT_PLUGIN = "@typescript-eslint/";
  private static final String ANGULAR_PLUGIN = "@angular-eslint/";
  private static final Pattern RULE_NAME = Pattern.compile("[a-z0-9][a-z0-9-]*");
  private static final String PREFIX = "ward:";

  private EslintRuleNames() {}

  /**
   * Returns the Ward rule ids of {@code name} for a file of {@code language}; empty when the name
   * is of another plugin or is not a rule name.
   */
  static List<String> wardIds(final String name, final String language) {
    if (name.startsWith(TYPESCRIPT_PLUGIN)) {
      return ids(TYPESCRIPT, name.substring(TYPESCRIPT_PLUGIN.length()));
    }
    if (name.startsWith(ANGULAR_PLUGIN)) {
      return ids(TYPESCRIPT, name.substring(ANGULAR_PLUGIN.length()));
    }
    return ids(language, name);
  }

  private static List<String> ids(final String language, final String rule) {
    if (!RULE_NAME.matcher(rule).matches()) {
      return List.of();
    }
    final String renamed = RENAMED.get(rule);
    final List<String> names = renamed == null ? List.of(rule) : List.of(rule, renamed);
    return names.stream().map(name -> PREFIX + language + "/" + name).toList();
  }
}
