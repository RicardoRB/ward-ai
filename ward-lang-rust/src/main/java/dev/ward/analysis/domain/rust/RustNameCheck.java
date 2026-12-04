package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * The lints about the names and the shape of items: acronyms in capitals, a parameter named like
 * another with an underscore, items after statements, too many bool fields or parameters, and the
 * names of enum variants and struct fields. Acronym and variant name lints
 * report only private items, because Ward cannot see which public items a crate exports. The {@code lint} option names which
 * one runs; {@code max} is the limit of the bool lints.
 */
public final class RustNameCheck extends RustSyntaxCheck {
  private static final String ACRONYMS = "upper-case-acronyms";
  private static final String UNDERSCORE = "duplicate-underscore-argument";
  private static final String AFTER_STATEMENTS = "items-after-statements";
  private static final String STRUCT_BOOLS = "struct-excessive-bools";
  private static final String PARAM_BOOLS = "fn-params-excessive-bools";
  private static final String VARIANTS = "enum-variant-names";
  private static final String FIELDS = "struct-field-names";
  private static final List<String> LINTS =
      List.of(ACRONYMS, UNDERSCORE, AFTER_STATEMENTS, STRUCT_BOOLS, PARAM_BOOLS, VARIANTS, FIELDS);
  private static final String ITEM = "item";
  private static final String VIS_ITEM = "visItem";
  private static final String STATEMENT = "statement";
  private static final String IDENTIFIER = "identifier";
  private static final String FUNCTION = "function_";
  private static final String BOOL = "bool";
  private static final int VARIANT_THRESHOLD = 3;
  private static final int FIELD_THRESHOLD = 3;
  private static final int ACRONYM_LENGTH = 2;

  private final String lint;
  private final int max;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @param max the most bool fields or parameters allowed
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustNameCheck(final String message, final String lint, final int max) {
    super(message);
    if (!LINTS.contains(lint)) {
      throw new IllegalArgumentException("unknown name lint: " + lint);
    }
    this.lint = lint;
    this.max = max;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    walk(root).forEach(node -> visit(node, found));
    return found;
  }

  private void visit(final SyntaxNode node, final List<Span> found) {
    if (ITEM.equals(node.kind())) {
      item(node, found);
    } else if (FUNCTION.equals(node.kind()) && UNDERSCORE.equals(lint)) {
      underscores(node, found);
    } else if ("statements".equals(node.kind()) && AFTER_STATEMENTS.equals(lint)) {
      afterStatements(node, found);
    }
  }

  private void item(final SyntaxNode item, final List<Span> found) {
    final SyntaxNode vis = RustTrees.child(item, VIS_ITEM);
    if (vis == null || vis.children().isEmpty()) {
      return;
    }
    final boolean exported = exported(vis);
    final SyntaxNode definition = vis.children().stream()
        .filter(child -> !"visibility".equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null);
    if (definition == null) {
      return;
    }
    switch (lint) {
      case ACRONYMS -> acronyms(definition, exported, found);
      case STRUCT_BOOLS -> structBools(item, vis, definition, found);
      case VARIANTS -> variants(vis, definition, exported, found);
      case FIELDS -> fields(vis, definition, found);
      case PARAM_BOOLS -> paramBools(definition, found);
      default -> {}
    }
  }

  /** Whether the item is plain {@code pub}, so that it may be exported. */
  private static boolean exported(final SyntaxNode vis) {
    final SyntaxNode visibility = RustTrees.child(vis, "visibility");
    return visibility != null && "pub".equals(RustTrees.text(visibility));
  }

  private static String name(final SyntaxNode definition) {
    final SyntaxNode identifier = RustTrees.find(definition, IDENTIFIER);
    return identifier == null ? "" : RustTrees.name(identifier);
  }

  private static boolean allUpper(final String name) {
    return name.length() > ACRONYM_LENGTH && name.chars().allMatch(c -> c >= 'A' && c <= 'Z');
  }

  private static void acronyms(
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    final Set<String> kinds = Set.of("struct_", "enumeration", "trait_", "typeAlias");
    if (exported || !kinds.contains(definition.kind())) {
      return;
    }
    final SyntaxNode identifier = RustTrees.find(definition, IDENTIFIER);
    if (identifier != null && allUpper(RustTrees.name(identifier))) {
      found.add(identifier.span());
    }
    if ("enumeration".equals(definition.kind())) {
      for (final SyntaxNode variant : RustTrees.all(definition, "enumItem")) {
        final SyntaxNode named = RustTrees.child(variant, IDENTIFIER);
        if (named != null && allUpper(RustTrees.name(named))) {
          found.add(named.span());
        }
      }
    }
  }

  private static void underscores(final SyntaxNode function, final List<Span> found) {
    final Map<String, Span> registered = new HashMap<>();
    for (final SyntaxNode param : params(function)) {
      final SyntaxNode pattern = RustTrees.find(param, "identifierPattern");
      if (pattern == null || RustTrees.text(pattern).contains("@")
          || RustTrees.find(param, "functionParamPattern") == null) {
        continue;
      }
      final String name = RustTrees.name(RustTrees.child(pattern, IDENTIFIER));
      if (name.startsWith("_")) {
        final Span earlier = registered.get(name.substring(1));
        if (earlier != null) {
          found.add(earlier);
        }
      } else {
        registered.put(name, param.span());
      }
    }
  }

  private static void afterStatements(final SyntaxNode statements, final List<Span> found) {
    final List<SyntaxNode> all = statements.children().stream()
        .filter(child -> STATEMENT.equals(child.kind()))
        .toList();
    if (all.size() < 2) {
      return;
    }
    boolean leading = true;
    for (final SyntaxNode statement : all) {
      final SyntaxNode item = RustTrees.child(statement, ITEM);
      final boolean isItem = item != null && itemStatement(item);
      if (!isItem) {
        leading = false;
      } else if (!leading && !macroRules(item)) {
        found.add(item.span());
      }
    }
  }

  /** Whether the statement is an item, not a macro call that the grammar files under items. */
  private static boolean itemStatement(final SyntaxNode item) {
    final SyntaxNode macro = RustTrees.child(item, "macroItem");
    return macro == null || RustTrees.find(macro, "macroInvocationSemi") == null;
  }

  private static boolean macroRules(final SyntaxNode item) {
    return RustTrees.child(item, "macroItem") != null;
  }

  private void structBools(
      final SyntaxNode item,
      final SyntaxNode vis,
      final SyntaxNode definition,
      final List<Span> found
  ) {
    if (!"struct_".equals(definition.kind())) {
      return;
    }
    final List<SyntaxNode> fields = new ArrayList<>(RustTrees.all(definition, "structField"));
    fields.addAll(RustTrees.all(definition, "tupleField"));
    final boolean repr = item.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .anyMatch(attribute -> RustTrees.text(attribute).startsWith("#[repr"));
    if (fields.size() > max && bools(fields) > max && !repr) {
      found.add(vis.span());
    }
  }

  private static long bools(final List<SyntaxNode> nodes) {
    return nodes.stream()
        .map(node -> RustTrees.child(node, "type_"))
        .filter(type -> type != null && BOOL.equals(RustTrees.text(type)))
        .count();
  }

  private void paramBools(final SyntaxNode definition, final List<Span> found) {
    if ("implementation".equals(definition.kind())) {
      final boolean traitImpl = RustTrees.child(definition, "traitImpl") != null;
      if (!traitImpl) {
        for (final SyntaxNode function : RustTrees.all(definition, FUNCTION)) {
          checkFunction(function, found);
        }
      }
    } else if (FUNCTION.equals(definition.kind()) || "trait_".equals(definition.kind())) {
      if (FUNCTION.equals(definition.kind())) {
        checkFunction(definition, found);
      } else {
        for (final SyntaxNode function : RustTrees.all(definition, FUNCTION)) {
          checkFunction(function, found);
        }
      }
    }
  }

  /** The parameters the function declares itself, not those of a function nested in its body. */
  private static List<SyntaxNode> params(final SyntaxNode function) {
    final SyntaxNode list = RustTrees.child(function, "functionParameters");
    return list == null ? List.of() : RustTrees.children(list, "functionParam");
  }

  private void checkFunction(final SyntaxNode function, final List<Span> found) {
    final boolean foreign = RustTrees.text(
        RustTrees.child(function, "functionQualifiers")
    ).contains("extern");
    final List<SyntaxNode> params = params(function);
    final SyntaxNode list = RustTrees.child(function, "functionParameters");
    final long self = list == null ? 0 : RustTrees.children(list, "selfParam").size();
    final long bools = params.stream()
        .map(param -> RustTrees.find(param, "type_"))
        .filter(type -> type != null && BOOL.equals(RustTrees.text(type)))
        .count();
    if (!foreign && params.size() + self > max && bools > max) {
      found.add(function.span());
    }
  }

  private static void variants(
      final SyntaxNode vis,
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    if (exported || !"enumeration".equals(definition.kind())) {
      return;
    }
    final List<SyntaxNode> variants = RustTrees.all(definition, "enumItem").stream()
        .map(variant -> RustTrees.child(variant, IDENTIFIER))
        .toList();
    if (variants.size() < VARIANT_THRESHOLD) {
      return;
    }
    final String item = name(definition);
    final List<String> names = variants.stream().map(RustTrees::name).toList();
    for (final SyntaxNode variant : variants) {
      final String text = RustTrees.name(variant);
      if (startsWithName(item, text) || endsWithName(item, text)) {
        found.add(variant.span());
      }
    }
    if (commonAffix(names)) {
      found.add(vis.span());
    }
  }

  private static boolean startsWithName(final String item, final String variant) {
    return variant.length() > item.length() + 1 && variant.startsWith(item)
        && !Character.isLowerCase(variant.charAt(item.length()))
        && !Character.isDigit(variant.charAt(item.length() + 1));
  }

  private static boolean endsWithName(final String item, final String variant) {
    return variant.endsWith(item) && (variant.length() == item.length()
        || !Character.isUpperCase(variant.charAt(variant.length() - item.length() - 1)));
  }

  private static boolean commonAffix(final List<String> names) {
    final List<List<String>> splits = names.stream().map(RustNameCheck::camelWords).toList();
    if (splits.stream().anyMatch(words -> words.size() == 1)) {
      return false;
    }
    final List<String> first = splits.get(0);
    int pre = first.size();
    int post = first.size();
    for (final List<String> words : splits) {
      pre = Math.min(pre, commonPrefix(first, words));
      post = Math.min(post, commonSuffix(first, words));
    }
    final int cut = pre;
    final boolean prefix = cut > 0 && !String.join("", first.subList(0, cut)).matches("_*")
        && splits.stream().allMatch(words -> hasLowercase(words.subList(cut, words.size())));
    return prefix || post > 0;
  }

  private static boolean hasLowercase(final List<String> words) {
    return words.stream().anyMatch(word -> word.chars().anyMatch(Character::isLowerCase));
  }

  private static int commonPrefix(final List<String> left, final List<String> right) {
    int at = 0;
    while (at < left.size() && at < right.size() && left.get(at).equals(right.get(at))) {
      at++;
    }
    return at;
  }

  private static int commonSuffix(final List<String> left, final List<String> right) {
    int at = 0;
    while (at < left.size() && at < right.size()
        && left.get(left.size() - 1 - at).equals(right.get(right.size() - 1 - at))) {
      at++;
    }
    return at;
  }

  private static List<String> camelWords(final String name) {
    final List<String> words = new ArrayList<>();
    int start = 0;
    for (int at = 1; at < name.length(); at++) {
      final char current = name.charAt(at);
      final char before = name.charAt(at - 1);
      final boolean next = at + 1 < name.length() && Character.isLowerCase(name.charAt(at + 1));
      if (Character.isUpperCase(current)
          && (!Character.isUpperCase(before) || next)) {
        words.add(name.substring(start, at));
        start = at;
      }
    }
    words.add(name.substring(start));
    return words;
  }

  private static void fields(
      final SyntaxNode vis,
      final SyntaxNode definition,
      final List<Span> found
  ) {
    final SyntaxNode named = RustTrees.child(definition, "structStruct");
    if (!"struct_".equals(definition.kind()) || named == null) {
      return;
    }
    final List<SyntaxNode> fields = RustTrees.all(named, "structField");
    if (fields.size() < FIELD_THRESHOLD) {
      return;
    }
    final List<String> names = fields.stream()
        .map(field -> RustTrees.name(RustTrees.child(field, IDENTIFIER)))
        .toList();
    final List<String> struct = List.of(snake(name(definition)).split("_"));
    for (int at = 0; at < fields.size(); at++) {
      repeated(struct, names.get(at), fields.get(at), found);
    }
    if (affix(names)) {
      found.add(vis.span());
    }
  }

  private static void repeated(
      final List<String> struct,
      final String field,
      final SyntaxNode node,
      final List<Span> found
  ) {
    final List<String> words = List.of(field.split("_", -1));
    if (words.size() < struct.size()) {
      return;
    }
    if (commonPrefix(struct, words) == struct.size()) {
      found.add(node.span());
    }
    if (words.size() > struct.size() && commonSuffix(struct, words) == struct.size()) {
      found.add(node.span());
    }
  }

  private static boolean affix(final List<String> names) {
    final List<List<String>> splits = names.stream().map(
        name -> List.of(name.split("_", -1))
    ).toList();
    if (splits.stream().anyMatch(words -> words.size() == 1)) {
      return false;
    }
    final List<String> first = splits.get(0);
    int pre = first.size();
    int post = first.size();
    for (final List<String> words : splits) {
      pre = Math.min(pre, commonPrefix(first, words));
      post = Math.min(post, commonSuffix(first, words));
    }
    final boolean prefix = pre > 0 && !String.join("_", first.subList(0, pre)).matches("_*");
    final boolean postfix = post > 0 && !String.join(
        "_",
        first.subList(first.size() - post, first.size())
    ).isEmpty();
    return prefix || postfix;
  }

  private static String snake(final String name) {
    final StringBuilder out = new StringBuilder();
    for (final String word : camelWords(name)) {
      if (out.length() > 0) {
        out.append('_');
      }
      out.append(word.toLowerCase(Locale.ROOT));
    }
    return out.toString();
  }
}
