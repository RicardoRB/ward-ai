package dev.ward.domain.suppression.node;

import dev.ward.domain.suppression.Suppression;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;

/**
 * Turns the ESLint directives of one file into suppressions. A directive that lists no rule is
 * blanket: it is not honored, because it hides rules the project never named.
 */
final class EslintDirectives {
  private final String language;
  private final int lastLine;
  private final List<Suppression> found = new ArrayList<>();
  private final Map<String, Open> open = new LinkedHashMap<>();

  /** A block {@code eslint-disable} that has not met its {@code eslint-enable} yet. */
  private record Open(int line, String reason) {}

  EslintDirectives(final String language, final int lastLine) {
    this.language = language;
    this.lastLine = lastLine;
  }

  /** Returns the suppressions of {@code comments}, in the order they end. */
  List<Suppression> collect(final List<JsComment> comments) {
    comments.forEach(
        comment ->
            EslintDirective.parse(comment.body()).ifPresent(directive -> apply(comment, directive))
    );
    open.keySet().stream().toList().forEach(id -> close(id, lastLine));
    return List.copyOf(found);
  }

  private void apply(final JsComment comment, final EslintDirective directive) {
    switch (directive.kind()) {
      case EslintDirective.DISABLE_NEXT_LINE ->
          single(comment, directive, comment.endLine() + 1);
      case EslintDirective.DISABLE_LINE -> single(comment, directive, comment.startLine());
      case EslintDirective.DISABLE -> disable(comment, directive);
      default -> enable(comment, directive);
    }
  }

  private void single(final JsComment comment, final EslintDirective directive, final int target) {
    if (comment.singleLine()) {
      found.addAll(
          ruleIds(directive)
              .map(
                  id ->
                      new Suppression(
                          directive.kind(),
                          comment.startLine(),
                          target,
                          target,
                          id,
                          directive.reason()
                      )
              )
              .toList()
      );
    }
  }

  private void disable(final JsComment comment, final EslintDirective directive) {
    ruleIds(directive)
        .forEach(id -> open.putIfAbsent(id, new Open(comment.startLine(), directive.reason())));
  }

  private void enable(final JsComment comment, final EslintDirective directive) {
    final List<String> ids =
        directive.names().isEmpty()
            ? open.keySet().stream().toList()
            : ruleIds(directive).toList();
    ids.forEach(id -> close(id, comment.startLine()));
  }

  private void close(final String id, final int endLine) {
    Optional.ofNullable(open.remove(id))
        .ifPresent(
            start ->
                found.add(
                    new Suppression(
                        EslintDirective.DISABLE,
                        start.line(),
                        start.line(),
                        endLine,
                        id,
                        start.reason()
                    )
                )
        );
  }

  private Stream<String> ruleIds(final EslintDirective directive) {
    return directive.names().stream()
        .flatMap(name -> EslintRuleNames.wardIds(name, language).stream())
        .distinct();
  }
}
