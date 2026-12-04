package dev.ward.domain.buildpolicy;

import java.util.List;

/**
 * {@code ward:build/wildcard-dependencies}: a Cargo dependency from a registry names a version
 * range, not {@code *}, which accepts every release including a breaking one.
 */
final class WildcardDependencies implements BuildPolicyRule {
  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    return input.model().declarations().stream()
        .filter(declaration -> declaration.kind() == DeclarationKind.REGISTRY_WILDCARD)
        .map(
            declaration ->
                new BuildPolicyFinding(
                    BuildRule.WILDCARD_DEPENDENCIES,
                    "wildcard dependency for " + declaration.name() + " in " + declaration.section()
                        + "; name the versions it supports.",
                    declaration.file(),
                    declaration.line()
                )
        )
        .toList();
  }
}
