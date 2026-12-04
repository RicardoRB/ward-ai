package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Set;

/**
 * Reports {@code let _ = m.lock()} and its relatives: binding a lock guard, or a {@code Result} of
 * one, to {@code _} drops the guard at once, so the lock protects nothing. The guard types are
 * those of {@code std::sync}: {@code MutexGuard}, {@code RwLockReadGuard} and {@code
 * RwLockWriteGuard}. The finding is at the {@code _}, where Clippy reports it.
 */
public final class RustLetUnderscoreLockCheck extends RustTypesCheck {
  private static final Set<String> GUARDS =
      Set.of("MutexGuard", "RwLockReadGuard", "RwLockWriteGuard");

  /** Creates the check with the message of each finding. */
  public RustLetUnderscoreLockCheck(final String message) {
    super(message);
  }

  @Override
  protected Span inspect(final SyntaxNode node, final Facts facts) {
    if (!"letStatement".equals(node.kind())) {
      return null;
    }
    final SyntaxNode pattern = RustTrees.child(node, RustKinds.PATTERN_NO_ALT);
    final SyntaxNode value = initializer(node);
    final boolean guard = pattern != null && "_".equals(RustTrees.text(pattern)) && value != null
        && facts.type(value).filter(RustLetUnderscoreLockCheck::holdsGuard).isPresent();
    return guard ? pattern.span() : null;
  }

  private static boolean holdsGuard(final TypeRef type) {
    return GUARDS.contains(type.name())
        || type.arguments().stream().anyMatch(RustLetUnderscoreLockCheck::holdsGuard);
  }

  private static SyntaxNode initializer(final SyntaxNode let) {
    final List<SyntaxNode> parts = let.children();
    for (int index = 0; index + 1 < parts.size(); index++) {
      if (RustTrees.isToken(parts.get(index), RustKinds.EQUALS)) {
        return parts.get(index + 1);
      }
    }
    return null;
  }
}
