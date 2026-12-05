package dev.ward.application.buildpolicy;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.domain.buildpolicy.BuildPolicyRules;
import dev.ward.domain.buildpolicy.BuildRule;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The Cargo rules that read the package metadata, the features, the wildcards and the lockfile. */
class CargoManifestRulesTest {
  private static final String HEAD = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n";

  @TempDir Path root;

  private List<String> run(final BuildRule rule, final String cargo) throws IOException {
    Files.writeString(root.resolve("Cargo.toml"), cargo);
    return BuildPolicyFixtures.findings(root, rule, Map.of());
  }

  @Test
  @DisplayName("a package that is not published needs no metadata")
  void anUnpublishedPackageNeedsNoMetadata() throws IOException {
    assertThat(run(BuildRule.CARGO_COMMON_METADATA, HEAD + "publish = false\n")).isEmpty();
    assertThat(run(BuildRule.CARGO_COMMON_METADATA, HEAD + "publish = []\n")).isEmpty();
    assertThat(run(BuildRule.CARGO_COMMON_METADATA, HEAD + "publish = [\"internal\"]\n"))
        .containsExactly("Cargo.toml:1");
    assertThat(run(BuildRule.CARGO_COMMON_METADATA, "[workspace]\nmembers = []\n")).isEmpty();
  }

  @Test
  @DisplayName("metadata inherited from the workspace counts as present")
  void inheritedMetadataCountsAsPresent() throws IOException {
    final String inherited =
        HEAD + "description.workspace = true\nlicense.workspace = true\n"
            + "repository.workspace = true\nkeywords = [\"a\"]\ncategories = []\n";
    assertThat(run(BuildRule.CARGO_COMMON_METADATA, inherited)).containsExactly("Cargo.toml:1");
  }

  @Test
  @DisplayName("a wildcard from a registry in a target table")
  void aWildcardInATargetTable() throws IOException {
    assertThat(
        run(
            BuildRule.WILDCARD_DEPENDENCIES,
            HEAD + "[target.'cfg(unix)'.dependencies]\nlibc = \"*\"\n"
        )
    )
        .containsExactly("Cargo.toml:6");
  }

  @Test
  @DisplayName("a lockfile with two versions of a crate")
  void twoVersionsInTheLockfile() throws IOException {
    Files.writeString(
        root.resolve("Cargo.lock"),
        "version = 4\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n"
            + "[[package]]\nname = \"a\"\nversion = \"2.0.0\"\n"
            + "[[package]]\nname = \"b\"\nversion = \"1.0.0\"\n"
    );
    assertThat(run(BuildRule.MULTIPLE_CRATE_VERSIONS, HEAD)).containsExactly("Cargo.lock:2");
    assertThat(run(BuildRule.NO_DYNAMIC_VERSION, HEAD)).isEmpty();
  }

  @Test
  void everyBuildRuleHasAnImplementation() {
    for (final BuildRule rule : BuildRule.values()) {
      assertThat(BuildPolicyRules.forRule(rule)).isNotNull();
    }
  }
}
