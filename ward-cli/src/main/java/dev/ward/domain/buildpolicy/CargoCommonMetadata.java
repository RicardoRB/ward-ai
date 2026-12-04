package dev.ward.domain.buildpolicy;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * {@code ward:build/cargo-common-metadata}: a Cargo package that can be published names its
 * description, license, repository, keywords and categories. One finding lists the missing fields
 * of a package.
 */
final class CargoCommonMetadata implements BuildPolicyRule {
  @Override
  public List<BuildPolicyFinding> check(final BuildPolicyInput input) {
    final Map<String, List<Declaration>> byPackage = new LinkedHashMap<>();
    for (final Declaration declaration : input.model().declarations()) {
      if (declaration.kind() == DeclarationKind.PACKAGE_METADATA) {
        byPackage
            .computeIfAbsent(
                declaration.file() + "\n" + declaration.name(),
                key -> new ArrayList<>()
            )
            .add(declaration);
      }
    }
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
