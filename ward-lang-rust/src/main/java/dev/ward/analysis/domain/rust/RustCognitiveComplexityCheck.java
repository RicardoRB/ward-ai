package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports a function whose cognitive complexity is above the threshold. The count starts at one and
 * adds one for each {@code if}, {@code while} and {@code for}, for each {@code match} with more
 * than one arm and for each match guard, for each {@code ?}, and for the branches inside the
 * assertion macros; it then takes off the {@code return}s and {@code ?}s, all of them when the
 * function returns a {@code Result} and half of them otherwise. Closures and nested items are
 * counted on their own, and only named functions are reported. A return type that is not obviously
 * a {@code Result} or not a {@code Result} may be an alias, so Ward then takes off all of them and
 * reports less, never more, than Clippy.
 */
public final class RustCognitiveComplexityCheck extends RustSyntaxCheck {
  private static final int DEFAULT_THRESHOLD = 25;
  private static final String RESULT = "Result";
  private static final String MATCH_EXPRESSION = "matchExpression";
  private static final String RETURN = "'return'";
  private static final String OTHER_TYPE = "-";
  private static final Set<String> BRANCHES =
      Set.of("ifExpression", "predicateLoopExpression", "iteratorLoopExpression");
  private static final Set<String> ISOLATED = Set.of("closureExpression", "function_");
  private static final Set<String> NOT_RESULT = Set.of(
      "Option",
      "Vec",
      "String",
      "Box",
      "Rc",
      "Arc",
      "HashMap",
      "HashSet",
      "BTreeMap",
      "BTreeSet",
      "bool",
      "char",
      "str",
      "u8",
      "u16",
      "u32",
      "u64",
      "u128",
      "usize",
      "i8",
      "i16",
      "i32",
      "i64",
      "i128",
      "isize",
      "f32",
      "f64",
      "Self",
      OTHER_TYPE
  );
  private static final Map<String, Integer> ASSERTS = Map.of(
      "assert",
      1,
      "assert_eq",
      1,
      "assert_ne",
      1,
      "debug_assert",
      2,
      "debug_assert_eq",
      2,
      "debug_assert_ne",
      2,
      "matches",
      1
  );

  private final int threshold;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param threshold the highest allowed complexity, or zero for Clippy's default of 25
   */
  public RustCognitiveComplexityCheck(final String message, final int threshold) {
    super(message);
    this.threshold = threshold > 0 ? threshold : DEFAULT_THRESHOLD;
  }

  /** The branches and the exits of one function body. */
  private static final class Tally {
    private int branches = 1;
    private int exits;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    walk(root)
        .filter(node -> "item".equals(node.kind()) || "associatedItem".equals(node.kind()))
        .forEach(item -> function(item, found));
    return found;
  }

  private void function(final SyntaxNode holder, final List<Span> found) {
    final SyntaxNode function = holder.children().stream()
        .flatMap(
            child -> "visItem".equals(child.kind()) ? child.children().stream() : Stream.of(child)
        )
        .filter(child -> "function_".equals(child.kind()))
        .findFirst()
        .orElse(null);
    final SyntaxNode body = function == null ? null : RustTrees.child(function, "blockExpression");
    if (body == null || test(holder)) {
      return;
    }
    final Tally tally = new Tally();
    count(body, tally);
    final int adjust = adjustment(function, tally.exits);
    final int complexity = tally.branches >= adjust ? tally.branches - adjust : tally.branches;
    if (complexity > threshold) {
      found.add(RustTrees.child(function, "identifier").span());
    }
  }

  private static boolean test(final SyntaxNode holder) {
    return holder.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .anyMatch(attribute -> "#[test]".equals(RustTrees.text(attribute)));
  }

  private static void count(final SyntaxNode node, final Tally tally) {
    for (final SyntaxNode child : node.children()) {
      if (ISOLATED.contains(child.kind()) || "item".equals(child.kind())
          && RustTrees.child(child, "macroItem") == null) {
        continue;
      }
      visit(node, child, tally);
      count(child, tally);
    }
  }

  private static void visit(final SyntaxNode parent, final SyntaxNode node, final Tally tally) {
    final String kind = node.kind();
    if (BRANCHES.contains(kind)) {
      tally.branches++;
    } else if (MATCH_EXPRESSION.equals(kind)) {
      tally.branches += arms(node);
    } else if (RETURN.equals(kind)) {
      tally.exits++;
    } else if ("'?'".equals(kind) && "expression".equals(parent.kind())) {
      tally.branches++;
      tally.exits++;
    } else if ("macroInvocation".equals(kind) || "macroInvocationSemi".equals(kind)) {
      tally.branches += macro(node);
    }
  }

  private static int arms(final SyntaxNode match) {
    final SyntaxNode list = RustTrees.child(match, "matchArms");
    if (list == null) {
      return 0;
    }
    final List<SyntaxNode> all = RustTrees.children(list, "matchArm");
    final long guards = all.stream().filter(
        arm -> RustTrees.child(arm, "matchArmGuard") != null
    ).count();
    return (all.size() > 1 ? 1 : 0) + (int)guards;
  }

  private static int macro(final SyntaxNode node) {
    final SyntaxNode path = RustTrees.child(node, "simplePath");
    if (path == null) {
      return 0;
    }
    final List<SyntaxNode> segments = RustTrees.children(path, "simplePathSegment");
    final String name = RustTrees.text(segments.get(segments.size() - 1));
    final int base = ASSERTS.getOrDefault(name, 0);
    return "matches".equals(name) && guarded(node) ? base + 1 : base;
  }

  private static boolean guarded(final SyntaxNode macro) {
    return walk(macro).anyMatch(node -> "if".equals(node.fields().get("text")));
  }

  /** How many branches the exits take off: all for a {@code Result}, half otherwise. */
  private static int adjustment(final SyntaxNode function, final int exits) {
    final String returned = returned(function);
    final boolean known = returned == null || NOT_RESULT.contains(returned);
    return RESULT.equals(returned) || !known ? exits : exits / 2;
  }

  /** The last segment of the returned path type, a dash for a type that is no path, or null. */
  private static String returned(final SyntaxNode function) {
    final SyntaxNode returned = RustTrees.child(function, "functionReturnType");
    if (returned == null) {
      return null;
    }
    final SyntaxNode type = RustTrees.find(returned, "type_");
    final SyntaxNode bounds = type == null ? null : RustTrees.child(type, "typeNoBounds");
    final SyntaxNode single =
        bounds == null ? null : RustTrees.child(bounds, "traitObjectTypeOneBound");
    if (single == null || RustTrees.child(single, "'dyn'") != null) {
      return OTHER_TYPE;
    }
    final SyntaxNode path = RustTrees.find(single, "typePath");
    final List<SyntaxNode> segments =
        path == null ? List.of() : RustTrees.children(path, "typePathSegment");
    if (segments.isEmpty()) {
      return OTHER_TYPE;
    }
    final SyntaxNode last = segments.get(segments.size() - 1);
    final SyntaxNode identifier = RustTrees.find(last, "identifier");
    // Self, crate and the like may name any alias: not in NOT_RESULT, so every exit counts.
    return RustTrees.name(identifier == null ? last : identifier);
  }
}
