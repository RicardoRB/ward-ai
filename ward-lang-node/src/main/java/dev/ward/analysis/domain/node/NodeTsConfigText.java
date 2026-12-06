package dev.ward.analysis.domain.node;

import dev.ward.analysis.domain.node.NodeManifest.Member;
import dev.ward.analysis.domain.node.NodeManifest.Value;
import dev.ward.analysis.domain.node.NodeProjectLayout.NodeTsConfig;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.logging.Level;
import java.util.logging.Logger;
import java.util.regex.Pattern;

/**
 * Reads the effective {@code baseUrl} and {@code paths} of the {@code tsconfig.json} files whose
 * text a run holds, following relative {@code extends} chains, as TypeScript resolves them.
 *
 * <p>shortcut: an {@code extends} that names a package is not followed, and a trailing comma
 * inside a string that looks like {@code ,}} is dropped with the comments; upgrade by resolving
 * package extends through {@code node_modules} and by a real JSONC reader.
 */
public final class NodeTsConfigText {
  private static final Logger LOGGER = Logger.getLogger(NodeTsConfigText.class.getName());
  private static final String TSCONFIG = "tsconfig.json";
  private static final String JSON_SUFFIX = ".json";
  private static final String EXTENDS = "extends";
  private static final String COMPILER_OPTIONS = "compilerOptions";
  private static final String BASE_URL = "baseUrl";
  private static final String PATHS = "paths";
  private static final String CURRENT = "./";
  private static final String PARENT = "../";
  private static final int MAX_EXTENDS_DEPTH = 10;
  private static final char QUOTE = '"';
  private static final char BACKSLASH = '\\';
  private static final char NEWLINE = '\n';
  private static final String LINE_COMMENT = "//";
  private static final String BLOCK_OPEN = "/*";
  private static final String BLOCK_CLOSE = "*/";
  private static final Pattern TRAILING_COMMA = Pattern.compile(",(\\s*[}\\]])");

  private NodeTsConfigText() {}

  /** One config's options after {@code extends}: root-relative base URL and base of the paths. */
  private record Effective(String baseUrl, String pathsBase, Map<String, List<String>> paths) {
    static Effective empty() {
      return new Effective(null, null, Map.of());
    }
  }

  /**
   * The effective config of every {@code tsconfig.json} among {@code texts}, a map of
   * project-relative path to file text. A config that does not parse is skipped.
   */
  public static List<NodeTsConfig> read(final Map<String, String> texts) {
    final List<NodeTsConfig> configs = new ArrayList<>();
    texts.keySet().stream()
        .filter(path -> TSCONFIG.equals(path) || path.endsWith("/" + TSCONFIG))
        .sorted()
        .forEach(
            path -> {
              final Effective effective = load(texts, path, 0);
              configs.add(
                  new NodeTsConfig(
                      NodePaths.parent(path),
                      effective.baseUrl(),
                      effective.pathsBase(),
                      effective.paths()
                  )
              );
            }
        );
    return configs;
  }

  private static Effective load(
      final Map<String,
      String> texts,
      final String path,
      final int depth
  ) {
    final Optional<NodeManifest> parsed = parse(texts.get(path));
    if (parsed.isEmpty()) {
      return Effective.empty();
    }
    final NodeManifest json = parsed.get();
    final String directory = NodePaths.parent(path);
    final Effective parent = inherited(texts, directory, json, depth);
    final Optional<Value.Obj> options =
        json.member(COMPILER_OPTIONS)
            .map(Member::value)
            .filter(Value.Obj.class::isInstance)
            .map(Value.Obj.class::cast);
    final String baseUrl = option(options, BASE_URL, Value.Text.class)
        .flatMap(text -> NodePaths.join(directory, text.value()))
        .orElse(parent.baseUrl());
    final Optional<Value.Obj> declared = option(options, PATHS, Value.Obj.class);
    if (declared.isEmpty()) {
      return new Effective(baseUrl, parent.pathsBase(), parent.paths());
    }
    return new Effective(baseUrl, baseUrl != null ? baseUrl : directory, targets(declared.get()));
  }

  private static <T extends Value> Optional<T> option(
      final Optional<Value.Obj> options,
      final String key,
      final Class<T> type
  ) {
    return options.flatMap(
        object ->
            object.members().stream()
                .filter(member -> key.equals(member.key()))
                .map(Member::value)
                .filter(type::isInstance)
                .map(type::cast)
                .findFirst()
    );
  }

  private static Effective inherited(
      final Map<String,
      String> texts,
      final String directory,
      final NodeManifest json,
      final int depth
  ) {
    final Optional<String> extended = json.text(EXTENDS);
    if (extended.isEmpty() || depth >= MAX_EXTENDS_DEPTH) {
      return Effective.empty();
    }
    final String name = extended.get();
    if (!name.startsWith(CURRENT) && !name.startsWith(PARENT)) {
      return Effective.empty();
    }
    final Optional<String> base =
        NodePaths.join(directory, name.endsWith(JSON_SUFFIX) ? name : name + JSON_SUFFIX)
            .filter(texts::containsKey);
    if (base.isEmpty()) {
      LOGGER.log(Level.FINE, "Skipping a tsconfig extends that names no file of the run");
      return Effective.empty();
    }
    return load(texts, base.get(), depth + 1);
  }

  private static Map<String, List<String>> targets(final Value.Obj declared) {
    final Map<String, List<String>> paths = new LinkedHashMap<>();
    for (final Member member : declared.members()) {
      if (member.value() instanceof Value.Array array) {
        paths.put(
            member.key(),
            array.items().stream()
                .filter(Value.Text.class::isInstance)
                .map(item -> ((Value.Text)item).value())
                .toList()
        );
      }
    }
    return paths;
  }

  private static Optional<NodeManifest> parse(final String text) {
    return NodeManifest.parse(TRAILING_COMMA.matcher(withoutComments(text)).replaceAll("$1"));
  }

  /** Drops line and block comments outside strings. */
  static String withoutComments(final String text) {
    final StringBuilder out = new StringBuilder(text.length());
    int at = 0;
    while (at < text.length()) {
      final char current = text.charAt(at);
      if (current == QUOTE) {
        at = copyString(text, at, out);
      } else if (text.startsWith(LINE_COMMENT, at)) {
        at = lineEnd(text, at);
      } else if (text.startsWith(BLOCK_OPEN, at)) {
        at = blockEnd(text, at);
      } else {
        out.append(current);
        at++;
      }
    }
    return out.toString();
  }

  /** Copies the string that starts at {@code from}, escapes included; returns the next index. */
  private static int copyString(final String text, final int from, final StringBuilder out) {
    int at = from;
    out.append(text.charAt(at++));
    while (at < text.length()) {
      final char current = text.charAt(at);
      out.append(current);
      at++;
      if (current == BACKSLASH && at < text.length()) {
        out.append(text.charAt(at++));
      } else if (current == QUOTE) {
        break;
      }
    }
    return at;
  }

  private static int lineEnd(final String text, final int from) {
    final int end = text.indexOf(NEWLINE, from);
    return end < 0 ? text.length() : end;
  }

  private static int blockEnd(final String text, final int from) {
    final int end = text.indexOf(BLOCK_CLOSE, from + BLOCK_OPEN.length());
    return end < 0 ? text.length() : end + BLOCK_CLOSE.length();
  }
}
