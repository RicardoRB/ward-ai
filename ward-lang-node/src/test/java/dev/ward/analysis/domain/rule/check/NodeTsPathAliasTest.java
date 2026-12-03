package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** The knip checks over imports written through the {@code paths} and {@code baseUrl} aliases. */
final class NodeTsPathAliasTest {
  @Test
  void aWildcardAliasIsNeitherUnlistedNorLeavesItsFileUnused() {
    final Map<String, String> sources = NodeTsPathFixtures.sources("import { b } from '@/lib/b';");
    final Map<String, String> manifests = NodeTsPathFixtures.manifests(
        NodeTsPathFixtures.ALIAS_ALL
    );

    assertThat(NodeTsPathFixtures.unlisted(sources, manifests)).isEmpty();
    assertThat(NodeTsPathFixtures.unusedFiles(sources, manifests)).isEmpty();
    assertThat(NodeTsPathFixtures.unresolved(sources, manifests)).isEmpty();
  }

  @Test
  void aSpecificAliasNextToTheWildcardResolvesToItsOwnTarget() {
    final String tsconfig =
        "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@/*\":[\"./src/*\"],"
            + "\"@/components/*\":[\"./ui/*\"]}}}";
    final Map<String, String> sources =
        Map.of(
            NodeTsPathFixtures.INDEX,
            "import { c } from '@/components/c';\nconsole.log(c);",
            "ui/c.ts",
            "export const c = 1;"
        );

    assertThat(
        NodeTsPathFixtures.unlisted(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
    assertThat(
        NodeTsPathFixtures.unusedFiles(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
  }

  @Test
  void anAliasWithSeveralTargetsUsesTheFirstThatExists() {
    final String tsconfig =
        "{\"compilerOptions\":{\"paths\":{\"@/*\":[\"./generated/*\",\"./src/*\"]}}}";
    final Map<String, String> sources = NodeTsPathFixtures.sources("import { b } from '@/lib/b';");

    assertThat(
        NodeTsPathFixtures.unlisted(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
    assertThat(
        NodeTsPathFixtures.unusedFiles(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
  }

  @Test
  void baseUrlResolvesABareImportOfAProjectFolder() {
    final String tsconfig = "{\"compilerOptions\":{\"baseUrl\":\"src\"}}";
    final Map<String, String> sources = NodeTsPathFixtures.sources("import { b } from 'lib/b';");

    assertThat(
        NodeTsPathFixtures.unlisted(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
    assertThat(
        NodeTsPathFixtures.unusedFiles(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
  }

  @Test
  void aTsconfigWithCommentsAndAnExtendedBaseSuppliesThePaths() {
    final Map<String, String> manifests = new HashMap<>();
    manifests.put("package.json", NodeTsPathFixtures.PACKAGE);
    manifests.put(
        NodeTsPathFixtures.TSCONFIG,
        "// app config\n{\n  \"extends\": \"./tsconfig.base\", /* shared */\n"
            + "  \"compilerOptions\": { \"strict\": true, },\n}\n"
    );
    manifests.put("tsconfig.base.json", NodeTsPathFixtures.ALIAS_ALL);
    final Map<String, String> sources = NodeTsPathFixtures.sources("import { b } from '@/lib/b';");

    assertThat(NodeTsPathFixtures.unlisted(sources, manifests)).isEmpty();
    assertThat(NodeTsPathFixtures.unusedFiles(sources, manifests)).isEmpty();
  }

  @Test
  void aWorkspacePackageUsesItsOwnTsconfig() {
    final Map<String, String> manifests = new HashMap<>();
    manifests.put("packages/web/package.json", NodeTsPathFixtures.PACKAGE);
    manifests.put("packages/web/tsconfig.json", NodeTsPathFixtures.ALIAS_ALL);
    manifests.put("packages/ui/package.json", NodeTsPathFixtures.PACKAGE);
    final Map<String, String> sources =
        Map.of(
            "packages/web/src/index.ts",
            "import { b } from '@/lib/b';\nconsole.log(b);",
            "packages/web/src/lib/b.ts",
            NodeTsPathFixtures.EXPORT_B,
            "packages/ui/src/index.ts",
            "import { x } from '@/lib/x';\nconsole.log(x);"
        );

    assertThat(NodeTsPathFixtures.unlisted(sources, manifests)).containsExactly("@/lib");
  }
}
