package dev.ward.infrastructure.rule.catalog;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlTable;

/** Finds the regex fields of a rule table and of its embedded {@code body}. */
final class RegexPatternWalker {
  private static final String BODY = "body";
  private static final Set<String> REGEX_KEYS =
      Set.of(
          "call",
          "class-decorator",
          "class-has",
          "class-lacks",
          "members",
          "exempt",
          "exempt-attribute",
          "alias",
          "member-decorator",
          "annotation",
          "method",
          "types",
          "paths",
          "ignore-pattern",
          "regex",
          "regexes"
      );
  private static final List<String> REGEX_SUFFIXES =
      List.of("text", "pattern", "regexp", "format");

  private RegexPatternWalker() {}

  /** Returns "path.key" -> pattern for every regex field of {@code rule}, in file order. */
  static Map<String, String> patternsOf(final TomlTable rule) {
    final Map<String, String> found = new LinkedHashMap<>();
    collect(rule, "", found);
    final String body = rule.getString(BODY);
    if (body != null) {
      collect(Toml.parse(body), "", found);
    }
    return found;
  }

  private static void collect(
      final TomlTable table,
      final String path,
      final Map<String,
      String> out
  ) {
    for (final String key : table.keySet()) {
      final String name = path.isEmpty() ? key : path + "." + key;
      final Object value = table.get(List.of(key));
      if (value instanceof TomlTable nested) {
        collect(nested, name, out);
      } else if (value instanceof TomlArray array) {
        collectArray(array, key, name, out);
      } else if (value instanceof String text && isRegexKey(key) && !BODY.equals(key)) {
        out.put(name, text);
      }
    }
  }

  private static void collectArray(
      final TomlArray array,
      final String key,
      final String name,
      final Map<String,
      String> out
  ) {
    for (int i = 0; i < array.size(); i++) {
      final Object element = array.get(i);
      if (element instanceof TomlTable nested) {
        collect(nested, name + "[" + i + "]", out);
      } else if (element instanceof String text && isRegexKey(key)) {
        out.put(name + "[" + i + "]", text);
      }
    }
  }

  private static boolean isRegexKey(final String key) {
    return REGEX_KEYS.contains(key) || REGEX_SUFFIXES.stream().anyMatch(key::endsWith);
  }
}
