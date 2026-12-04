package dev.ward.domain.buildpolicy;

import java.util.List;
import java.util.Optional;

/**
 * {@code ward:build/redundant-feature-names}: a Cargo feature name does not start with {@code use-},
 * {@code use_}, {@code with-} or {@code with_}, nor end with {@code -support} or {@code _support},
 * because every feature says that it enables something.
 */
final class RedundantFeatureNames implements BuildPolicyRule {
  private static final List<String> PREFIXES = List.of("use-", "use_", "with-", "with_");
  private static final List<String> SUFFIXES = List.of("-support", "_support");

  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    return input.model().declarations().stream()
        .filter(declaration -> declaration.kind() == DeclarationKind.FEATURE)
        .flatMap(declaration -> finding(declaration).stream())
        .toList();
  }

  private static Optional<BuildPolicyFinding> finding(final Declaration feature) {
    final String name = feature.name();
    return affix(name)
        .map(
            what ->
                new BuildPolicyFinding(
                    BuildRule.REDUNDANT_FEATURE_NAMES,
                    "the " + what + " of feature " + name + " is redundant; drop it from the name.",
                    feature.file(),
                    feature.line()
                )
        );
  }

  private static Optional<String> affix(final String name) {
    final Optional<String> prefix =
        PREFIXES.stream()
            .filter(candidate -> name.length() > candidate.length() && name.startsWith(candidate))
            .findFirst()
            .map(candidate -> candidate + " prefix");
    return prefix.or(
        () ->
            SUFFIXES.stream()
                .filter(candidate -> name.length() > candidate.length() && name.endsWith(candidate))
                .findFirst()
                .map(candidate -> candidate + " suffix")
    );
  }
}
