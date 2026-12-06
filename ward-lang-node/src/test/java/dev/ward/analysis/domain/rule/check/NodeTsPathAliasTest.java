package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.ProjectMatch;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** The knip checks over imports written through the {@code paths} and {@code baseUrl} aliases. */
final class NodeTsPathAliasTest {
  private static final String MESSAGE = "{value}";
  private static final String PACKAGE = "{\"name\":\"app\",\"main\":\"src/index.ts\"}";
  private static final String TSCONFIG = "tsconfig.json";
  private static final String ALIAS_ALL =
      "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@/*\":[\"./src/*\"]}}}";
  private static final String INDEX = "src/index.ts";
  private static final String LIB = "src/lib/b.ts";
  private static final String EXPORT_B = "export const b = 1;";
  private static final String LEFT_PAD = "left-pad";

  private static Map<String, String> sources(final String importLine) {
    return Map.of(INDEX, importLine + "\nconsole.log(b);", LIB, EXPORT_B);
  }

  private static List<String> unlisted(
      final Map<String,
      String> sources,
      final Map<String,
      String> manifests
  ) {
    return ProjectFixtures.messages(
        new NodeUnlistedImportCheck(MESSAGE)
            .project(ProjectFixtures.trees(sources), ProjectFixtures.manifests(manifests))
    );
  }

  private static List<String> unusedFiles(
      final Map<String,
      String> sources,
      final Map<String,
      String> manifests
  ) {
    final List<ProjectMatch> found =
        new NodeUnusedFileCheck(MESSAGE)
            .project(ProjectFixtures.trees(sources), ProjectFixtures.manifests(manifests));
    return found.stream().map(ProjectMatch::path).toList();
  }

  private static List<String> unresolved(
      final Map<String,
      String> sources,
      final Map<String,
      String> manifests
  ) {
    return ProjectFixtures.messages(
        new NodeUnresolvedImportCheck(MESSAGE)
            .project(ProjectFixtures.trees(sources), ProjectFixtures.manifests(manifests))
    );
  }

  private static Map<String, String> manifests(final String tsconfig) {
    return Map.of("package.json", PACKAGE, TSCONFIG, tsconfig);
  }

  @Test
  void aWildcardAliasIsNeitherUnlistedNorLeavesItsFileUnused() {
    final Map<String, String> sources = sources("import { b } from '@/lib/b';");
    final Map<String, String> manifests = manifests(ALIAS_ALL);

    assertThat(unlisted(sources, manifests)).isEmpty();
    assertThat(unusedFiles(sources, manifests)).isEmpty();
    assertThat(unresolved(sources, manifests)).isEmpty();
  }

  @Test
  void aSpecificAliasNextToTheWildcardResolvesToItsOwnTarget() {
    final String tsconfig =
        "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@/*\":[\"./src/*\"],"
            + "\"@/components/*\":[\"./ui/*\"]}}}";
    final Map<String, String> sources =
        Map.of(
            INDEX,
            "import { c } from '@/components/c';\nconsole.log(c);",
            "ui/c.ts",
            "export const c = 1;"
        );

    assertThat(unlisted(sources, manifests(tsconfig))).isEmpty();
    assertThat(unusedFiles(sources, manifests(tsconfig))).isEmpty();
  }

  @Test
  void anAliasWithSeveralTargetsUsesTheFirstThatExists() {
    final String tsconfig =
        "{\"compilerOptions\":{\"paths\":{\"@/*\":[\"./generated/*\",\"./src/*\"]}}}";
    final Map<String, String> sources = sources("import { b } from '@/lib/b';");

    assertThat(unlisted(sources, manifests(tsconfig))).isEmpty();
    assertThat(unusedFiles(sources, manifests(tsconfig))).isEmpty();
  }

  @Test
  void baseUrlResolvesABareImportOfAProjectFolder() {
    final String tsconfig = "{\"compilerOptions\":{\"baseUrl\":\"src\"}}";
    final Map<String, String> sources = sources("import { b } from 'lib/b';");

    assertThat(unlisted(sources, manifests(tsconfig))).isEmpty();
    assertThat(unusedFiles(sources, manifests(tsconfig))).isEmpty();
  }

  @Test
  void aTsconfigWithCommentsAndAnExtendedBaseSuppliesThePaths() {
    final Map<String, String> manifests = new HashMap<>();
    manifests.put("package.json", PACKAGE);
    manifests.put(
        TSCONFIG,
        "// app config\n{\n  \"extends\": \"./tsconfig.base\", /* shared */\n"
            + "  \"compilerOptions\": { \"strict\": true, },\n}\n"
    );
    manifests.put("tsconfig.base.json", ALIAS_ALL);
    final Map<String, String> sources = sources("import { b } from '@/lib/b';");

    assertThat(unlisted(sources, manifests)).isEmpty();
    assertThat(unusedFiles(sources, manifests)).isEmpty();
  }

  @Test
  void aWorkspacePackageUsesItsOwnTsconfig() {
    final Map<String, String> manifests = new HashMap<>();
    manifests.put("packages/web/package.json", PACKAGE);
    manifests.put("packages/web/tsconfig.json", ALIAS_ALL);
    manifests.put("packages/ui/package.json", PACKAGE);
    final Map<String, String> sources =
        Map.of(
            "packages/web/src/index.ts",
            "import { b } from '@/lib/b';\nconsole.log(b);",
            "packages/web/src/lib/b.ts",
            EXPORT_B,
            "packages/ui/src/index.ts",
            "import { x } from '@/lib/x';\nconsole.log(x);"
        );

    assertThat(unlisted(sources, manifests)).containsExactly("@/lib");
  }

  @Test
  void anAliasWithNoFileIsUnresolvedAndNotUnlisted() {
    final Map<String, String> sources = sources("import { b } from '@/missing';");

    assertThat(unlisted(sources, manifests(ALIAS_ALL))).isEmpty();
    assertThat(unresolved(sources, manifests(ALIAS_ALL))).containsExactly("@/missing");
  }

  @Test
  void aPackageNobodyListsStaysUnlistedBesideAnAlias() {
    final Map<String, String> sources =
        Map.of(
            INDEX,
            "import { b } from '@/lib/b';\nimport l from 'left-pad';\nconsole.log(b, l);",
            LIB,
            EXPORT_B
        );

    assertThat(unlisted(sources, manifests(ALIAS_ALL))).containsExactly(LEFT_PAD);
    assertThat(unresolved(sources, manifests(ALIAS_ALL))).isEmpty();
  }

  @Test
  void aFileNobodyImportsStaysUnusedBesideAnAlias() {
    final Map<String, String> sources = new HashMap<>(sources("import { b } from '@/lib/b';"));
    sources.put("src/orphan.ts", "export const o = 1;");

    assertThat(unusedFiles(sources, manifests(ALIAS_ALL))).containsExactly("src/orphan.ts");
  }

  @Test
  void aCatchAllPatternDoesNotMakeEveryPackageAnAlias() {
    final String tsconfig = "{\"compilerOptions\":{\"paths\":{\"*\":[\"./types/*\"]}}}";
    final Map<String, String> sources = sources("import l from 'left-pad';");

    assertThat(unlisted(sources, manifests(tsconfig))).containsExactly(LEFT_PAD);
    assertThat(unresolved(sources, manifests(tsconfig))).isEmpty();
  }
}
