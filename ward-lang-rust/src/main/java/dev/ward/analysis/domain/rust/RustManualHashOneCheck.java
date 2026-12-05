package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code let mut h = s.build_hasher(); value.hash(&mut h); h.finish()} as three statements
 * of one block, the last one the tail: {@code s.hash_one(value)} hashes a value with a {@code
 * BuildHasher} in one call. The hasher is not used anywhere else.
 */
public final class RustManualHashOneCheck extends RustSyntaxCheck {
  private static final Pattern BUILD = Pattern.compile("^.+\\.build_hasher\\(\\)$");
  private static final int WINDOW = 3;

  /** Creates the check with the message of each finding. */
  public RustManualHashOneCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> hashes(code(statements)).stream())
        .toList();
  }

  private static List<Span> hashes(final List<SyntaxNode> statements) {
    final int index = statements.size() - WINDOW;
    return index >= 0 && hashesOne(statements, index)
        ? List.of(statements.get(index + 2).span())
        : List.of();
  }

  private static boolean hashesOne(final List<SyntaxNode> statements, final int index) {
    final Optional<RustLets.Let> let = RustLets.simple(statements.get(index));
    if (let.isEmpty() || !let.get().mutable() || let.get().init() == null) {
      return false;
    }
    final String hasher = let.get().name();
    final Matcher call =
        Pattern.compile("^.+\\.hash\\(&mut" + Pattern.quote(hasher) + "\\);$")
            .matcher(RustTrees.text(statements.get(index + 1)));
    return BUILD.matcher(RustTrees.text(let.get().init())).matches()
        && call.matches()
        && RustNames.mentions(statements.get(index + 1), hasher) == 1
        && RustTrees.text(statements.get(index + 2)).equals(hasher + ".finish()");
  }
}
