package dev.ward.domain.buildpolicy;

import java.util.List;
import java.util.Optional;

/**
 * {@code ward:build/negative-feature-names}: a Cargo feature name does not start with {@code no-},
 * {@code no_}, {@code not-} or {@code not_}, because a feature adds functionality.
 */
final class NegativeFeatureNames implements BuildPolicyRule {
  private static final List<String> PREFIXES = List.of("no-", "no_", "not-", "not_");

  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    return input.model().declarations().stream()
        .filter(declaration -> declaration.kind() == DeclarationKind.FEATURE)
        .flatMap(declaration -> finding(declaration).stream())
        .toList();
  }

  private static Optional<BuildPolicyFinding> finding(final Declaration feature) {
    return PREFIXES.stream()
        .filter(prefix -> feature.name().length() > prefix.length())
        .filter(prefix -> feature.name().startsWith(prefix))
        .findFirst()
        .map(
            prefix ->
                new BuildPolicyFinding(
                    BuildRule.NEGATIVE_FEATURE_NAMES,
                    "the " + prefix + " prefix of feature " + feature.name() + " is negative;"
                        + " name the functionality it adds.",
                    feature.file(),
                    feature.line()
                )
        );
  }
}
