package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.rule.ProjectFiles;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * The commands a project runs, from its {@code package.json} scripts and the gate commands of its
 * {@code ward.toml}, and the files they name. A source file that a command names, for example as
 * {@code --config <file>}, is an entry point: no import reaches it, the tool reads it.
 */
final class NodeToolCommands {
  private static final String WARD_CONFIG = "ward.toml";
  private static final String QUOTES = "\"'`";
  private static final String OPTION_PREFIX = "--";
  private static final String ASSIGN = "=";
  private static final List<String> SECTIONS =
      List.of("dependencies", "devDependencies", "optionalDependencies");
  private static final Pattern SOURCE_FILE = Pattern.compile("\\.(ts|tsx|js|jsx|mjs|cjs|mts|cts)$");

  /**
   * A tool that reads a config file by its name when no command names it, as knip's plugin of that
   * tool does: the file counts as an entry when the tool is a dependency or a command runs it.
   */
  private static final List<ToolConfig> TOOL_CONFIGS =
      List.of(
          // knip dependency-cruiser plugin
          new ToolConfig(
              Pattern.compile("(^|/)\\.dependency-cruiser\\.(js|cjs|mjs)$"),
              "dependency-cruiser",
              "depcruise"
          )
      );

  private NodeToolCommands() {}

  /** The tokens of one command line, and the directory its relative paths start from. */
  record Command(String directory, List<String> tokens) {}

  /** A config file name pattern, the package that reads it and the binary of that package. */
  private record ToolConfig(Pattern file, String pkg, String bin) {}

  /** Every script of the manifests, and the gate commands of the root {@code ward.toml}. */
  static List<Command> of(
      final ProjectFiles files,
      final Collection<NodeManifests.Manifest> manifests
  ) {
    final List<Command> commands = new ArrayList<>();
    for (final NodeManifests.Manifest owner : manifests) {
      NodeManifests.texts(owner.manifest(), "scripts")
          .forEach(script -> commands.add(command(owner.directory(), script)));
    }
    files
        .text(WARD_CONFIG)
        .ifPresent(
            text ->
                NodeConfigText.gateCommands(text).forEach(line -> commands.add(command("", line)))
        );
    return commands;
  }

  private static Command command(final String directory, final String line) {
    return new Command(directory, List.of(line.trim().split("\\s+")));
  }

  /** The source files that a command names, as an argument or as the value of an option. */
  static Set<String> sources(final List<Command> commands, final Set<String> paths) {
    final Set<String> named = new HashSet<>();
    for (final Command command : commands) {
      for (final String token : command.tokens()) {
        final String path = NodeEntryPoints.resolveFrom(command.directory(), clean(token));
        if (SOURCE_FILE.matcher(path).find() && paths.contains(path)) {
          named.add(path);
        }
      }
    }
    return named;
  }

  /** The config files that a tool reads by name, for each tool that the project uses. */
  static Set<String> toolConfigs(
      final List<Command> commands,
      final Collection<NodeManifests.Manifest> manifests,
      final Set<String> paths
  ) {
    final Set<String> used = new HashSet<>();
    commands.forEach(command -> used.addAll(command.tokens()));
    manifests.forEach(owner -> used.addAll(NodeManifests.names(owner.manifest(), SECTIONS)));
    final Set<String> found = new HashSet<>();
    for (final ToolConfig tool : TOOL_CONFIGS) {
      if (used.contains(tool.pkg()) || used.contains(tool.bin())) {
        paths.stream().filter(path -> tool.file().matcher(path).find()).forEach(found::add);
      }
    }
    return found;
  }

  /** A token without its quotes, and an {@code --option=value} token as its value. */
  private static String clean(final String token) {
    final String unquoted = strip(token);
    final int assign = unquoted.indexOf(ASSIGN);
    return unquoted.startsWith(OPTION_PREFIX) && assign >= 0
        ? strip(unquoted.substring(assign + 1))
        : unquoted;
  }

  private static String strip(final String token) {
    int start = 0;
    int end = token.length();
    while (start < end && QUOTES.indexOf(token.charAt(start)) >= 0) {
      start++;
    } while (end > start && QUOTES.indexOf(token.charAt(end - 1)) >= 0) {
      end--;
    }
    return token.substring(start, end);
  }
}
