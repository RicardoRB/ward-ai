package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.node.NodeModuleResolver;
import dev.ward.analysis.domain.node.NodeProjectLayout;
import dev.ward.analysis.domain.node.NodeTsConfigText;
import dev.ward.analysis.domain.rule.ProjectFiles;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Builds the module resolver of the dead-code checks, so an import written through the {@code
 * paths} or {@code baseUrl} of a {@code tsconfig.json} resolves to the file it names.
 */
final class NodeTsPaths {
  private static final String JSON_SUFFIX = ".json";
  private static final String TSCONFIG = "tsconfig";

  private NodeTsPaths() {}

  /** The resolver over {@code known} files and the tsconfig files that {@code files} holds. */
  static NodeModuleResolver resolver(final Set<String> known, final ProjectFiles files) {
    final Map<String, String> configs = new HashMap<>();
    for (final String path : files.paths()) {
      if (path.endsWith(JSON_SUFFIX) && path.contains(TSCONFIG)) {
        files.text(path).ifPresent(text -> configs.put(path, text));
      }
    }
    return new NodeModuleResolver(
        new NodeProjectLayout(known, NodeTsConfigText.read(configs), List.of())
    );
  }
}
