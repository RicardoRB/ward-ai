package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code for (k, _) in &map} and {@code for (_, v) in map.iter()} (also {@code &mut map}
 * and {@code iter_mut}, or the bare name) where {@code map} is a {@code HashMap} or {@code BTreeMap} that the source
 * states and one half of the pair is unused: {@code keys} or {@code values} walks just that half.
 */
public final class RustForKvMapCheck extends RustTypedCheck {
  private static final Pattern PAIR = Pattern.compile("^\\((\\w+|_),(\\w+|_)\\)$");
  private static final Pattern MAP =
      Pattern.compile("^(?:&(?:mut)?(\\w+)|(\\w+)\\.(?:iter|iter_mut)\\(\\)|(\\w+))$");
  private static final Set<String> MAPS = Set.of("HashMap", "BTreeMap");
  private static final String WILDCARD = "_";
  private static final int GROUPS = 3;

  /** Creates the check with the message of each finding. */
  public RustForKvMapCheck(final String message) {
    super(message);
  }

  @Override
  Span target(final SyntaxNode node, final Scope scope) {
    if (!RustLoops.FOR.equals(node.kind())) {
      return null;
    }
    final SyntaxNode pattern = RustTrees.child(node, RustKinds.PATTERN);
    final SyntaxNode source = RustTrees.child(node, RustKinds.EXPRESSION);
    if (pattern == null || source == null) {
      return null;
    }
    final Matcher pair = PAIR.matcher(RustTrees.text(pattern));
    final Matcher map = MAP.matcher(RustTrees.text(source));
    if (!pair.matches() || !map.matches() || halves(pair) != 1) {
      return null;
    }
    final String name = firstGroup(map);
    return MAPS.contains(scope.receiver(name, "").type()) ? node.span() : null;
  }

  private static String firstGroup(final Matcher map) {
    for (int group = 1; group <= GROUPS; group++) {
      if (map.group(group) != null) {
        return map.group(group);
      }
    }
    return "";
  }

  private static int halves(final Matcher pair) {
    return (WILDCARD.equals(pair.group(1)) ? 1 : 0) + (WILDCARD.equals(pair.group(2)) ? 1 : 0);
  }
}
