package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;

/**
 * Reports, among the children of each node of the filter's kinds, every child of an item kind whose
 * key repeats an earlier child's key. The key is the text of the child's first {@code key} node, or
 * the child's whole text when no key kind is given. A child that has no node of the key kind is not
 * compared. A child that holds a node of one of the accessor kinds (a getter or a setter) does not
 * repeat an earlier child of the same key that holds a node of another accessor kind: the two define
 * one property.
 */
public final class DuplicateCheck implements UnitCheck {
  private final NodeFilter filter;
  private final Set<String> items;
  private final Optional<String> keyKind;
  private final Set<String> accessors;
  private final String message;

  /**
   * Creates the check, with no accessor kinds.
   *
   * @param filter the parents whose children are compared
   * @param items the kinds of the children to compare
   * @param keyKind the kind of the node whose text is the key, if not the whole child
   * @param message the message; {@code {value}} is the key
   */
  public DuplicateCheck(
      final NodeFilter filter,
      final Set<String> items,
      final Optional<String> keyKind,
      final String message
  ) {
    this(filter, items, keyKind, Set.of(), message);
  }

  /**
   * Creates the check.
   *
   * @param filter the parents whose children are compared
   * @param items the kinds of the children to compare
   * @param keyKind the kind of the node whose text is the key, if not the whole child
   * @param accessors the kinds of the nodes that mark a getter or a setter; one of each kind may
   *     share a key
   * @param message the message; {@code {value}} is the key
   */
  public DuplicateCheck(
      final NodeFilter filter,
      final Set<String> items,
      final Optional<String> keyKind,
      final Set<String> accessors,
      final String message
  ) {
    this.filter = Objects.requireNonNull(filter, "filter");
    this.items = Set.copyOf(items);
    this.keyKind = Objects.requireNonNull(keyKind, "keyKind");
    this.accessors = Set.copyOf(accessors);
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  public List<RuleMatch> check(final SyntaxNode root, final SourceFile file) {
    final List<RuleMatch> matches = new ArrayList<>();
    filter.select(root, file).forEach(visit -> repeats(visit.node(), matches));
    return List.copyOf(matches);
  }

  private void repeats(final SyntaxNode parent, final List<RuleMatch> matches) {
    final Map<String, Set<String>> seen = new HashMap<>();
    for (final SyntaxNode child : parent.children()) {
      if (items.contains(child.kind())) {
        key(child)
            .filter(key -> !freshRole(seen, key, role(child)))
            .ifPresent(
                key ->
                    matches.add(CheckSupport.at(child.span(), CheckSupport.fill(message, key, "")))
            );
      }
    }
  }

  /** Records the role under the key; false when an earlier child of that key conflicts with it. */
  private static boolean freshRole(
      final Map<String,
      Set<String>> seen,
      final String key,
      final String role
  ) {
    final Set<String> roles = seen.computeIfAbsent(key, ignored -> new HashSet<>());
    final boolean conflict =
        !roles.isEmpty() && (role.isEmpty() || roles.contains(role) || roles.contains(""));
    roles.add(role);
    return !conflict;
  }

  /** The accessor kind that {@code child} holds, or an empty text for a plain item. */
  private String role(final SyntaxNode child) {
    return accessors.stream()
        .filter(kind -> SyntaxWalk.firstDescendant(child, kind, filter.kinds()).isPresent())
        .findFirst()
        .orElse("");
  }

  /**
   * The key of {@code child}; a child without the key kind has none and is not compared. The search
   * does not enter a nested node of the parents' kinds, whose items belong to another parent.
   */
  private Optional<String> key(final SyntaxNode child) {
    if (keyKind.isEmpty()) {
      return Optional.of(SyntaxWalk.text(child));
    }
    return SyntaxWalk.firstDescendant(child, keyKind.get(), filter.kinds()).map(SyntaxWalk::text);
  }
}
