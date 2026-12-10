package dev.ward.analysis.domain.swift;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * Reports a declaration without an explicit access-control keyword, like SwiftLint's {@code
 * explicit_acl}: types, type aliases, protocols, functions, initializers, subscripts and
 * variables. A declaration whose only access modifiers carry a detail, such as {@code
 * private(set)}, still counts as having none. Members of a protocol, of a {@code private} or
 * {@code fileprivate} type or extension, direct members of an extension that has an access
 * modifier, enum cases, deinitializers and anything inside a body or closure are not read. The
 * finding is at the keyword that introduces the declaration, after its modifiers.
 */
public final class SwiftExplicitAclCheck implements RuleCheck {
  private static final Set<String> TYPES =
      Set.of("class_declaration", "struct_declaration", "enum_declaration");
  private static final Set<String> SINGLE =
      Set.of(
          "function_declaration",
          "initializer_declaration",
          "subscript_declaration",
          "variable_declaration",
          "constant_declaration",
          "typealias_declaration",
          "protocol_declaration"
      );
  private static final Set<String> OPAQUE = Set.of("code_block", "closure_expression");
  private static final Set<String> KEYWORDS =
      Set.of(
          "class",
          "actor",
          "struct",
          "enum",
          "protocol",
          "typealias",
          "func",
          "init",
          "subscript",
          "var",
          "let"
      );
  private static final Set<String> NOT_KEYWORD_SIDE =
      Set.of("attributes", "access_level_modifier", "declaration_modifiers");
  private static final Set<String> HIDING = Set.of("private", "fileprivate");
  private static final String EXTENSION = "extension_declaration";
  private static final String ACCESS = "access_level_modifier";
  private static final String MODIFIERS = "declaration_modifiers";
  private static final String MODIFIER = "declaration_modifier";
  private static final String HEAD_SUFFIX = "_head";
  private static final String TEXT = "text";

  private final String message;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   */
  public SwiftExplicitAclCheck(final String message) {
    this.message = message;
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    final List<RuleMatch> matches = new ArrayList<>();
    visit(root, true, matches);
    return List.copyOf(matches);
  }

  /** Visits {@code node}; {@code checked} is false directly inside an extension with a modifier. */
  private void visit(final SyntaxNode node, final boolean checked, final List<RuleMatch> matches) {
    final String kind = node.kind();
    if (OPAQUE.contains(kind)) {
      return;
    }
    if (SINGLE.contains(kind)) {
      report(node, checked, matches);
    } else if (TYPES.contains(kind)) {
      report(node, checked, matches);
      descend(node, true, matches);
    } else if (EXTENSION.equals(kind)) {
      descend(node, accessModifiers(node).isEmpty(), matches);
    } else {
      node.children().forEach(child -> visit(child, checked, matches));
    }
  }

  /** Visits the members of a type or extension, unless it is private or fileprivate. */
  private void descend(
      final SyntaxNode type,
      final boolean checked,
      final List<RuleMatch> matches
  ) {
    if (!hidden(type)) {
      type.children().forEach(child -> visit(child, checked, matches));
    }
  }

  private void report(
      final SyntaxNode declaration,
      final boolean checked,
      final List<RuleMatch> out
  ) {
    if (checked && lacksAccess(accessModifiers(declaration))) {
      keyword(declaration).ifPresent(token -> out.add(SwiftTrees.at(token, message)));
    }
  }

  private static boolean lacksAccess(final List<SyntaxNode> modifiers) {
    return modifiers.stream().allMatch(modifier -> modifier.children().size() > 1);
  }

  private static boolean hidden(final SyntaxNode declaration) {
    return accessModifiers(declaration).stream()
        .anyMatch(
            modifier -> HIDING.contains(SwiftTrees.leaves(modifier).get(0).fields().get(TEXT))
        );
  }

  private static List<SyntaxNode> accessModifiers(final SyntaxNode declaration) {
    final List<SyntaxNode> found = new ArrayList<>();
    collectModifiers(declaration, found);
    return found;
  }

  private static void collectModifiers(final SyntaxNode node, final List<SyntaxNode> found) {
    for (final SyntaxNode child : node.children()) {
      final String kind = child.kind();
      if (ACCESS.equals(kind)) {
        found.add(child);
      } else if (MODIFIERS.equals(kind) || MODIFIER.equals(kind) || kind.endsWith(HEAD_SUFFIX)) {
        collectModifiers(child, found);
      }
    }
  }

  /** Returns the first keyword token of the declaration that is not part of its modifiers. */
  private static Optional<SyntaxNode> keyword(final SyntaxNode node) {
    if (node.children().isEmpty()) {
      return KEYWORDS.contains(node.fields().get(TEXT)) ? Optional.of(node) : Optional.empty();
    }
    for (final SyntaxNode child : node.children()) {
      if (NOT_KEYWORD_SIDE.contains(child.kind()) || OPAQUE.contains(child.kind())) {
        continue;
      }
      final Optional<SyntaxNode> found = keyword(child);
      if (found.isPresent()) {
        return found;
      }
    }
    return Optional.empty();
  }
}
