package dev.ward.domain.buildpolicy;

import java.util.List;
import java.util.Optional;

/** The build policy rules: one row per rule with its id, preset membership and options. */
public enum BuildRule {
  PLUGIN_VERSION_PINNED(
      "plugin-version-pinned",
      "Every build plugin names a version.",
      true,
      List.of()
  ),
  NO_DYNAMIC_VERSION(
      "no-dynamic-version",
      "No dependency or plugin uses a dynamic version range.",
      true,
      List.of()
  ),
  MINIMUM_BUILD_TOOL_VERSION(
      "minimum-build-tool-version",
      "The build tool is at least the minimum version.",
      true,
      List.of("maven", "gradle", "npm", "pnpm", "yarn", "bun", "uv")
  ),
  DUPLICATE_DEPENDENCY_DECLARATION(
      "duplicate-dependency-declaration",
      "No dependency is declared twice in one build file.",
      true,
      List.of()
  ),
  DEPENDENCY_CONVERGENCE(
      "dependency-convergence",
      "Every dependency resolves to one version across the dependency tree.",
      false,
      List.of()
  ),
  REQUIRE_UPPER_BOUND(
      "require-upper-bound",
      "No transitive dependency asks for a higher version than the one resolved.",
      false,
      List.of()
  ),
  CARGO_COMMON_METADATA(
      "cargo-common-metadata",
      "A publishable Cargo package names its description, license, repository, keywords and"
          + " categories.",
      true,
      List.of()
  ),
  MULTIPLE_CRATE_VERSIONS(
      "multiple-crate-versions",
      "Cargo.lock resolves each crate to one version.",
      true,
      List.of()
  ),
  NEGATIVE_FEATURE_NAMES(
      "negative-feature-names",
      "No Cargo feature name starts with no or not.",
      true,
      List.of()
  ),
  REDUNDANT_FEATURE_NAMES(
      "redundant-feature-names",
      "No Cargo feature name starts with use or with, or ends with support.",
      true,
      List.of()
  ),
  WILDCARD_DEPENDENCIES(
      "wildcard-dependencies",
      "No Cargo dependency from a registry asks for any version.",
      true,
      List.of()
  );

  /** The prefix of every build rule id. */
  public static final String PREFIX = "ward:build/";

  private final String ruleName;
  private final String description;
  private final boolean strict;
  private final List<String> options;

  BuildRule(
      final String ruleName,
      final String description,
      final boolean strict,
      final List<String> options
  ) {
    this.ruleName = ruleName;
    this.description = description;
    this.strict = strict;
    this.options = options;
  }

  /** Returns the rule name, such as {@code no-dynamic-version}. */
  public String ruleName() {
    return ruleName;
  }

  /** Returns the one-line description of the rule. */
  public String description() {
    return description;
  }

  /** Returns the rule id, such as {@code ward:build/no-dynamic-version}. */
  public String id() {
    return PREFIX + ruleName;
  }

  /** Returns whether the {@code strict} preset selects the rule. */
  public boolean strict() {
    return strict;
  }

  /** Returns the option names of the rule; each is a string. */
  public List<String> options() {
    return List.copyOf(options);
  }

  /** Returns the rule with {@code name}, as written in {@code [select]} (without prefix). */
  public static Optional<BuildRule> byName(final String name) {
    return List.of(values()).stream().filter(rule -> rule.ruleName.equals(name)).findFirst();
  }

  /** Returns the rule with the id {@code id}, such as {@code ward:build/no-dynamic-version}. */
  public static Optional<BuildRule> byId(final String id) {
    return id.startsWith(PREFIX) ? byName(id.substring(PREFIX.length())) : Optional.empty();
  }
}
