package dev.ward.domain.suppression.node;

import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * An ESLint directive comment: {@code eslint-disable-next-line}, {@code eslint-disable-line},
 * {@code eslint-disable} or {@code eslint-enable}, with the rule names it lists and the description
 * after {@code --}.
 *
 * @param kind the directive keyword
 * @param names the listed rule names; empty for a directive that lists none
 * @param reason the description, empty when there is none
 */
record EslintDirective(String kind, List<String> names, String reason) {
  static final String DISABLE_NEXT_LINE = "eslint-disable-next-line";
  static final String DISABLE_LINE = "eslint-disable-line";
  static final String DISABLE = "eslint-disable";
  static final String ENABLE = "eslint-enable";
  private static final Pattern DIRECTIVE =
      Pattern.compile(
          "\\s*(eslint-disable-next-line|eslint-disable-line|eslint-disable|eslint-enable)"
              + "(?:\\s+(.*))?",
          Pattern.DOTALL
      );
  private static final Pattern DESCRIPTION = Pattern.compile("(?:^|\\s)--(?:\\s|$)");
  private static final String NAME_SEPARATOR = ",";

  /** Copies the names. */
  EslintDirective {
    names = List.copyOf(names);
  }

  /** Returns the directive that the comment {@code body} holds, or empty for another comment. */
  static Optional<EslintDirective> parse(final String body) {
    final Matcher matcher = DIRECTIVE.matcher(body);
    if (!matcher.matches()) {
      return Optional.empty();
    }
    final String rest = matcher.group(2) == null ? "" : matcher.group(2);
    final Matcher description = DESCRIPTION.matcher(rest);
    final boolean described = description.find();
    final String list = described ? rest.substring(0, description.start()) : rest;
    final String reason = described ? rest.substring(description.end()).strip() : "";
    return Optional.of(new EslintDirective(matcher.group(1), names(list), reason));
  }

  private static List<String> names(final String list) {
    return Arrays.stream(list.split(NAME_SEPARATOR))
        .map(String::strip)
        .filter(name -> !name.isEmpty())
        .toList();
  }
}
