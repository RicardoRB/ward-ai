package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.rule.ProjectMatch;
import java.util.List;
import java.util.Map;

/** Shared sources and runners of the path-alias tests of the knip checks. */
final class NodeTsPathFixtures {
  static final String MESSAGE = "{value}";
  static final String PACKAGE = "{\"name\":\"app\",\"main\":\"src/index.ts\"}";
  static final String TSCONFIG = "tsconfig.json";
  static final String ALIAS_ALL =
      "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@/*\":[\"./src/*\"]}}}";
  static final String INDEX = "src/index.ts";
  static final String LIB = "src/lib/b.ts";
  static final String EXPORT_B = "export const b = 1;";
  static final String LEFT_PAD = "left-pad";

  private NodeTsPathFixtures() {}

  static Map<String, String> sources(final String importLine) {
    return Map.of(INDEX, importLine + "\nconsole.log(b);", LIB, EXPORT_B);
  }

  static List<String> unlisted(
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

  static List<String> unusedFiles(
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

  static List<String> unresolved(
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

  static Map<String, String> manifests(final String tsconfig) {
    return Map.of("package.json", PACKAGE, TSCONFIG, tsconfig);
  }
}
