package dev.ward.domain.buildpolicy;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeSet;
import java.util.stream.Collectors;

/**
 * {@code ward:build/multiple-crate-versions}: {@code Cargo.lock} resolves a crate to one version.
 * One finding names the crate and its versions, at the first entry of the lockfile.
 */
final class MultipleCrateVersions implements BuildPolicyRule {
  private static final int DIVERGENT = 2;

  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    final Map<String, List<Declaration>> byCrate =
        input.model().declarations().stream()
            .filter(declaration -> declaration.kind() == DeclarationKind.LOCKED_PACKAGE)
            .collect(
                Collectors.groupingBy(
                    declaration -> declaration.file() + "\n" + declaration.name(),
                    LinkedHashMap::new,
                    Collectors.toList()
                )
            );
    return byCrate.values().stream()
        .map(MultipleCrateVersions::finding)
        .flatMap(Optional::stream)
        .toList();
  }

  private static Optional<BuildPolicyFinding> finding(final List<Declaration> entries) {
    final Set<String> versions =
        entries.stream().map(Declaration::version).collect(Collectors.toCollection(TreeSet::new));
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
