package dev.ward.domain.buildpolicy;

/** Creates the implementation of a build rule. */
public final class BuildPolicyRules {
  private BuildPolicyRules() {}

  /** Returns the implementation of {@code rule}. */
  public static BuildPolicyRule forRule(final BuildRule rule) {
    return switch (rule) {
      case PLUGIN_VERSION_PINNED -> new PluginVersionPinned();
      case NO_DYNAMIC_VERSION -> new NoDynamicVersion();
      case MINIMUM_BUILD_TOOL_VERSION -> new MinimumBuildToolVersion();
      case DUPLICATE_DEPENDENCY_DECLARATION -> new DuplicateDependencyDeclaration();
      case REQUIRE_UPPER_BOUND -> new RequireUpperBound();
      default -> forCargoRule(rule);
    };
  }

  private static BuildPolicyRule forCargoRule(final BuildRule rule) {
    return switch (rule) {
      case CARGO_COMMON_METADATA -> new CargoCommonMetadata();
      case MULTIPLE_CRATE_VERSIONS -> new MultipleCrateVersions();
      case NEGATIVE_FEATURE_NAMES -> new NegativeFeatureNames();
      case REDUNDANT_FEATURE_NAMES -> new RedundantFeatureNames();
      case WILDCARD_DEPENDENCIES -> new WildcardDependencies();
      default -> new DependencyConvergence();
    };
  }
}
