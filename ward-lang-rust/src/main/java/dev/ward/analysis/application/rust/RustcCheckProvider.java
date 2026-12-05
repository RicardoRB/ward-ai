package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import dev.ward.analysis.domain.rust.RustDuplicateAttributesCheck;
import dev.ward.analysis.domain.rust.RustExplicitOutlivesCheck;
import dev.ward.analysis.domain.rust.RustIrrefutableLetCheck;
import dev.ward.analysis.domain.rust.RustNamedArgumentsCheck;
import dev.ward.analysis.domain.rust.RustNoMangleConstCheck;
import dev.ward.analysis.domain.rust.RustRedundantLifetimesCheck;
import dev.ward.analysis.domain.rust.RustRepeatedReprsCheck;
import dev.ward.analysis.domain.rust.RustSingleUseLifetimesCheck;
import dev.ward.analysis.domain.rust.RustStaticMutRefsCheck;
import dev.ward.analysis.domain.rust.RustTypeAliasBoundsCheck;
import dev.ward.analysis.domain.rust.RustUnusedBracesCheck;
import dev.ward.analysis.domain.rust.RustUnusedDocCommentsCheck;
import dev.ward.analysis.domain.rust.RustUnusedLabelsCheck;
import dev.ward.analysis.domain.rust.RustUnusedLifetimesCheck;
import dev.ward.analysis.domain.rust.RustUnusedUnsafeCheck;
import java.util.Map;
import java.util.function.Function;

/** The declarative checks of the Rust rules that follow a rustc lint. */
public final class RustcCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        entry("rust-duplicate-macro-attributes", RustDuplicateAttributesCheck::macros),
        entry("rust-unused-attributes", RustDuplicateAttributesCheck::builtins),
        entry("rust-irrefutable-let", RustIrrefutableLetCheck::new),
        entry("rust-named-arguments", RustNamedArgumentsCheck::new),
        entry("rust-no-mangle-const", RustNoMangleConstCheck::new),
        entry("rust-repeated-reprs", RustRepeatedReprsCheck::new),
        entry("rust-static-mut-refs", RustStaticMutRefsCheck::new),
        entry("rust-type-alias-bounds", RustTypeAliasBoundsCheck::new),
        entry("rust-unused-braces", RustUnusedBracesCheck::new),
        entry("rust-unused-unsafe", RustUnusedUnsafeCheck::new),
        entry("rust-explicit-outlives", RustExplicitOutlivesCheck::new),
        entry("rust-redundant-lifetimes", RustRedundantLifetimesCheck::new),
        entry("rust-single-use-lifetimes", RustSingleUseLifetimesCheck::new),
        entry("rust-unused-doc-comments", RustUnusedDocCommentsCheck::new),
        entry("rust-unused-labels", RustUnusedLabelsCheck::new),
        entry("rust-unused-lifetimes", RustUnusedLifetimesCheck::new)
    );
  }

  /** A check that is built from the message of its rule. */
  private static Map.Entry<String, CheckFactory> entry(
      final String name,
      final Function<String,
      RuleCheck> create
  ) {
    return Map.entry(name, toml -> create.apply(TomlValues.required(toml, MESSAGE)));
  }
}
