package dev.ward.domain.buildpolicy;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/**
 * {@code ward:build/cargo-common-metadata}: a Cargo package that can be published names its
 * description, license, repository, keywords and categories. One finding lists the missing fields
 * of a package.
 */
final class CargoCommonMetadata implements BuildPolicyRule {
  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    final Map<String, List<Declaration>> byPackage =
        input.model().declarations().stream()
            .filter(declaration -> declaration.kind() == DeclarationKind.PACKAGE_METADATA)
            .collect(
                Collectors.groupingBy(
                    declaration -> declaration.file() + "\n" + declaration.name(),
                    LinkedHashMap::new,
                    Collectors.toList()
                )
            );
    return byPackage.values().stream().map(CargoCommonMetadata::finding).toList();
  }

  private static BuildPolicyFinding finding(final List<Declaration> missing) {
    final Declaration first = missing.getFirst();
    final String fields = String.join(", ", missing.stream().map(Declaration::section).toList());
    return new BuildPolicyFinding(
        BuildRule.CARGO_COMMON_METADATA,
        "package " + first.name() + " is missing " + fields + " metadata.",
        first.file(),
        first.line()
    );
  }
}
