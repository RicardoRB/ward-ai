package dev.ward.analysis.domain.rule.check;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** The knip checks keep reporting what is wrong beside imports written through an alias. */
final class NodeTsPathAliasBesideTest {
  @Test
  void anAliasWithNoFileIsUnresolvedAndNotUnlisted() {
    final Map<String, String> sources = NodeTsPathFixtures.sources(
        "import { b } from '@/missing';"
    );

    assertThat(
        NodeTsPathFixtures.unlisted(
            sources,
            NodeTsPathFixtures.manifests(NodeTsPathFixtures.ALIAS_ALL)
        )
    ).isEmpty();
    assertThat(
        NodeTsPathFixtures.unresolved(
            sources,
            NodeTsPathFixtures.manifests(NodeTsPathFixtures.ALIAS_ALL)
        )
    ).containsExactly("@/missing");
  }

  @Test
  void aPackageNobodyListsStaysUnlistedBesideAnAlias() {
    final Map<String, String> sources =
        Map.of(
            NodeTsPathFixtures.INDEX,
            "import { b } from '@/lib/b';\nimport l from 'left-pad';\nconsole.log(b, l);",
            NodeTsPathFixtures.LIB,
            NodeTsPathFixtures.EXPORT_B
        );

    assertThat(
        NodeTsPathFixtures.unlisted(
            sources,
            NodeTsPathFixtures.manifests(NodeTsPathFixtures.ALIAS_ALL)
        )
    ).containsExactly(NodeTsPathFixtures.LEFT_PAD);
    assertThat(
        NodeTsPathFixtures.unresolved(
            sources,
            NodeTsPathFixtures.manifests(NodeTsPathFixtures.ALIAS_ALL)
        )
    ).isEmpty();
  }

  @Test
  void aFileNobodyImportsStaysUnusedBesideAnAlias() {
    final Map<String, String> sources = new HashMap<>(
        NodeTsPathFixtures.sources("import { b } from '@/lib/b';")
    );
    sources.put("src/orphan.ts", "export const o = 1;");

    assertThat(
        NodeTsPathFixtures.unusedFiles(
            sources,
            NodeTsPathFixtures.manifests(NodeTsPathFixtures.ALIAS_ALL)
        )
    ).containsExactly("src/orphan.ts");
  }

  @Test
  void aCatchAllPatternDoesNotMakeEveryPackageAnAlias() {
    final String tsconfig = "{\"compilerOptions\":{\"paths\":{\"*\":[\"./types/*\"]}}}";
    final Map<String, String> sources = NodeTsPathFixtures.sources("import l from 'left-pad';");

    assertThat(
        NodeTsPathFixtures.unlisted(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).containsExactly(NodeTsPathFixtures.LEFT_PAD);
    assertThat(
        NodeTsPathFixtures.unresolved(sources, NodeTsPathFixtures.manifests(tsconfig))
    ).isEmpty();
  }
}
