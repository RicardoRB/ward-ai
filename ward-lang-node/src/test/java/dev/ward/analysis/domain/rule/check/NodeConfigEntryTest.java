package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.ProjectMatch;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** A tool config file that only a script, a gate command or its tool's convention names. */
final class NodeConfigEntryTest {
  private static final String CONFIG = ".dependency-cruiser.mjs";
  private static final String EXPORT_DEFAULT = "export default {};";
  private static final String INDEX = "src/index.ts";
  private static final String USED = "export const a = 1;";
  private static final String PACKAGE = "package.json";
  private static final String WARD = "ward.toml";
  private static final String LISTED =
      "{\"name\":\"app\",\"devDependencies\":{\"dependency-cruiser\":\"^16.0.0\"}}";
  private static final String UNLISTED = "{\"name\":\"app\"}";
  private static final String DEPS_SCRIPT = "{\"scripts\":{\"deps\":\"";

  private static List<String> unusedFiles(final Map<String, String> manifests) {
    final List<ProjectMatch> found =
        new NodeUnusedFileCheck("unused")
            .project(
                ProjectFixtures.trees(Map.of(INDEX, USED, CONFIG, EXPORT_DEFAULT)),
                ProjectFixtures.manifests(manifests)
            );
    return found.stream().map(ProjectMatch::path).toList();
  }

  private static List<String> unusedExports(final Map<String, String> manifests) {
    final List<ProjectMatch> found =
        new NodeUnusedExportCheck("unused {value}", false)
            .project(
                ProjectFixtures.trees(Map.of(INDEX, USED, CONFIG, EXPORT_DEFAULT)),
                ProjectFixtures.manifests(manifests)
            );
    return found.stream()
        .map(ProjectMatch::path)
        .filter(CONFIG::equals)
        .toList();
  }

  @Test
  void aGateCommandThatNamesTheConfigMakesItAnEntry() {
    final Map<String, String> manifests =
        Map.of(
            PACKAGE,
            UNLISTED,
            WARD,
            "[checks.depcruise]\ncommand = \"pnpm exec depcruise . --config " + CONFIG + "\"\n"
        );

    assertThat(unusedFiles(manifests)).isEmpty();
    assertThat(unusedExports(manifests)).isEmpty();
  }

  @Test
  void aScriptThatNamesTheConfigAfterAFlagOrAnEqualsSignMakesItAnEntry() {
    final String flag = DEPS_SCRIPT + "depcruise src --config \\\"./" + CONFIG + "\\\"\"}}";
    final String equals = DEPS_SCRIPT + "depcruise src --config=" + CONFIG + "\"}}";

    assertThat(unusedFiles(Map.of(PACKAGE, flag))).isEmpty();
    assertThat(unusedFiles(Map.of(PACKAGE, equals))).isEmpty();
  }

  @Test
  void aWorkspaceScriptNamesAConfigOfTheRootThroughParentFolders() {
    final Map<String, String> manifests =
        Map.of(
            "packages/web/package.json",
            DEPS_SCRIPT + "depcruise src --config ../../" + CONFIG + "\"}}"
        );

    assertThat(unusedFiles(manifests)).isEmpty();
  }

  @Test
  void theToolsConventionMakesItsConfigAnEntryWhenTheToolIsListed() {
    assertThat(unusedFiles(Map.of(PACKAGE, LISTED))).isEmpty();
    assertThat(unusedExports(Map.of(PACKAGE, LISTED))).isEmpty();
  }

  @Test
  void aScriptThatRunsTheToolMakesItsConfigAnEntryEvenWhenTheToolIsNotListed() {
    assertThat(unusedFiles(Map.of(PACKAGE, DEPS_SCRIPT + "depcruise src\"}}"))).isEmpty();
  }

  @Test
  void theSameFileWithNoToolAnywhereIsStillUnusedWithAnUnusedExport() {
    final Map<String, String> manifests =
        Map.of(
            PACKAGE,
            "{\"scripts\":{\"build\":\"tsc\"}}",
            WARD,
            "[checks.build]\ncommand = \"tsc\"\n"
        );

    assertThat(unusedFiles(manifests)).containsExactly(CONFIG);
    assertThat(unusedExports(manifests)).containsExactly(CONFIG);
  }

  @Test
  void aConfigNamedByNothingAndAnotherToolsScriptStayUnused() {
    final Map<String, String> manifests =
        Map.of(
            PACKAGE,
            "{\"devDependencies\":{\"eslint\":\"^9\"},"
                + "\"scripts\":{\"x\":\"eslint . --config other.mjs\"}}"
        );

    assertThat(unusedFiles(manifests)).containsExactly(CONFIG);
  }
}
