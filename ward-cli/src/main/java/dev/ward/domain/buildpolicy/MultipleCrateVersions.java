package dev.ward.domain.buildpolicy;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeSet;

/**
 * {@code ward:build/multiple-crate-versions}: {@code Cargo.lock} resolves a crate to one version.
 * One finding names the crate and its versions, at the first entry of the lockfile.
 */
final class MultipleCrateVersions implements BuildPolicyRule {
  private static final int DIVERGENT = 2;

  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    final Map<String, List<Declaration>> byCrate = new LinkedHashMap<>();
    for (final Declaration declaration : input.model().declarations()) {
      if (declaration.kind() == DeclarationKind.LOCKED_PACKAGE) {
        byCrate
            .computeIfAbsent(
                declaration.file() + "\n" + declaration.name(),
                key -> new ArrayList<>()
            )
            .add(declaration);
      }
    }
    return byCrate.values().stream()
        .map(MultipleCrateVersions::finding)
        .flatMap(Optional::stream)
        .toList();
  }

  private static Optional<BuildPolicyFinding> finding(final List<Declaration> entries) {
    final TreeSet<String> versions = new TreeSet<>();
    entries.forEach(entry -> versions.add(entry.version()));
    if (versions.size() < DIVERGENT) {
      return Optional.empty();
    }
    final Declaration first = entries.getFirst();
    return Optional.of(
        new BuildPolicyFinding(
            BuildRule.MULTIPLE_CRATE_VERSIONS,
            "multiple versions for dependency " + first.name() + ": " + String.join(", ", versions),
            first.file(),
            first.line()
        )
    );
  }
}
