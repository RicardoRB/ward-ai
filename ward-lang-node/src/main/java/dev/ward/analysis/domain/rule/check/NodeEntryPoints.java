package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.node.NodeManifest.Member;
import dev.ward.analysis.domain.node.NodeManifest.Value;
import dev.ward.analysis.domain.rule.ProjectFiles;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * The entry points of a project: the files its manifests name, and by convention the index, test
 * and config files. Unused-file and unused-export reports skip them.
 */
final class NodeEntryPoints {
  private static final List<String> ENTRY_FIELDS =
      List.of("main", "module", "types", "typings", "bin", "exports");
  private static final String WILDCARD = "*";
  private static final String PARENT = "..";
  private static final String CURRENT = ".";
  private static final String INDEX_HTML = "index.html";
  private static final Pattern SCRIPT_SOURCE =
      Pattern.compile("<script[^>]*\\ssrc\\s*=\\s*[\"']([^\"']+)[\"']");
  private static final Pattern CONVENTIONAL_ENTRY =
      Pattern.compile(
          "(^|/)index\\.(ts|tsx|js|jsx|mjs|cjs|mts|cts)$"
              + "|\\.(test|spec|config)\\.(ts|tsx|js|jsx|mjs|cjs|mts|cts)$"
      );

  private NodeEntryPoints() {}

  /**
   * The project files that are entry points: the manifest fields that name a file (main, module,
   * types, bin, exports) and the script arguments that name a source file, resolved from the
   * manifest's directory, and by convention an index file, a test or a config file.
   */
  static Set<String> entryPaths(final ProjectFiles files, final Set<String> paths) {
    final Set<String> entries = new HashSet<>();
    paths.stream().filter(path -> CONVENTIONAL_ENTRY.matcher(path).find()).forEach(entries::add);
    entries.addAll(indexHtmlEntries(files, paths));
    final Collection<NodeManifests.Manifest> manifests = NodeManifests.byDirectory(files).values();
    final List<NodeToolCommands.Command> commands = NodeToolCommands.of(files, manifests);
    entries.addAll(NodeToolCommands.sources(commands, paths));
    entries.addAll(NodeToolCommands.toolConfigs(commands, manifests, paths));
    manifests.forEach(owner -> entries.addAll(fieldEntries(owner, paths)));
    return entries;
  }

  /**
   * The scripts that the root {@code index.html} loads, as Vite's entries: a script whose source is
   * a project file, with a leading {@code /} naming the project root.
   */
  private static Set<String> indexHtmlEntries(final ProjectFiles files, final Set<String> paths) {
    final Set<String> entries = new HashSet<>();
    files
        .text(INDEX_HTML)
        .ifPresent(
            html ->
                SCRIPT_SOURCE
                    .matcher(html)
                    .results()
                    .map(match -> match.group(1))
                    .map(
                        source ->
                            resolveFrom("", source.startsWith("/") ? source.substring(1) : source)
                    )
                    .filter(paths::contains)
                    .forEach(entries::add)
        );
    return entries;
  }

  /** The files that a manifest's entry fields name. */
  private static Set<String> fieldEntries(
      final NodeManifests.Manifest owner,
      final Set<String> paths
  ) {
    final Set<String> entries = new HashSet<>();
    for (final String field : ENTRY_FIELDS) {
      owner
          .manifest()
          .member(field)
          .map(Member::value)
          .ifPresent(value -> addNamed(owner, value, paths, entries));
    }
    return entries;
  }

  private static void addNamed(
      final NodeManifests.Manifest owner,
      final Value value,
      final Set<String> paths,
      final Set<String> entries
  ) {
    for (final String text : textLeaves(value)) {
      final String path = resolveFrom(owner.directory(), text);
      if (text.contains(WILDCARD)) {
        entries.addAll(matching(path, paths));
      } else if (paths.contains(path)) {
        entries.add(path);
      }
    }
  }

  /** The project files that a wildcard target names, where {@code *} matches any text. */
  private static Set<String> matching(final String pattern, final Set<String> paths) {
    final Pattern regex =
        Pattern.compile(
            String.join(".*", Arrays.stream(pattern.split("\\*", -1)).map(Pattern::quote).toList())
        );
    final Set<String> found = new HashSet<>();
    paths.stream().filter(path -> regex.matcher(path).matches()).forEach(found::add);
    return found;
  }

  /**
   * The text values of a JSON value, at any depth: a string, or the strings inside an object or
   * array.
   */
  static List<String> textLeaves(final Value value) {
    final List<String> texts = new ArrayList<>();
    if (value instanceof Value.Text text) {
      texts.add(text.value());
    } else if (value instanceof Value.Array array) {
      array.items().forEach(item -> texts.addAll(textLeaves(item)));
    } else if (value instanceof Value.Obj object) {
      object.members().forEach(member -> texts.addAll(textLeaves(member.value())));
    }
    return texts;
  }

  /**
   * The project-relative path of {@code value} written relative to {@code directory}, with {@code .}
   * and {@code ..} segments folded. A value that climbs out of the project is kept as written.
   */
  static String resolveFrom(final String directory, final String value) {
    final Deque<String> segments = new ArrayDeque<>();
    for (final String part : (directory + "/" + value).split("/")) {
      if (PARENT.equals(part)) {
        if (segments.isEmpty()) {
          return directory.isEmpty() ? value : directory + "/" + value;
        }
        segments.removeLast();
      } else if (!part.isEmpty() && !CURRENT.equals(part)) {
        segments.addLast(part);
      }
    }
    return String.join("/", segments);
  }
}
