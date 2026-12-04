package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import dev.ward.analysis.domain.rust.RustAlmostSwappedCheck;
import dev.ward.analysis.domain.rust.RustGetFirstCheck;
import dev.ward.analysis.domain.rust.RustIfsSameCondCheck;
import dev.ward.analysis.domain.rust.RustInvalidRegexCheck;
import dev.ward.analysis.domain.rust.RustLenZeroCheck;
import dev.ward.analysis.domain.rust.RustMapCloneCheck;
import dev.ward.analysis.domain.rust.RustMissingCommaCheck;
import dev.ward.analysis.domain.rust.RustNeverLoopCheck;
import dev.ward.analysis.domain.rust.RustOutOfBoundsIndexingCheck;
import dev.ward.analysis.domain.rust.RustRedundantClosureCheck;
import dev.ward.analysis.domain.rust.RustUndocumentedUnsafeCheck;
import java.util.Map;
import java.util.function.Function;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        entry("rust-almost-swapped", RustAlmostSwappedCheck::new),
        entry("rust-get-first", RustGetFirstCheck::new),
        entry("rust-ifs-same-cond", RustIfsSameCondCheck::new),
        entry("rust-invalid-regex", RustInvalidRegexCheck::new),
        entry("rust-len-zero", RustLenZeroCheck::new),
        entry("rust-map-clone", RustMapCloneCheck::new),
        entry("rust-missing-comma", RustMissingCommaCheck::new),
        entry("rust-never-loop", RustNeverLoopCheck::new),
        entry("rust-out-of-bounds-indexing", RustOutOfBoundsIndexingCheck::new),
        entry("rust-redundant-closure", RustRedundantClosureCheck::new),
        entry("rust-undocumented-unsafe", RustUndocumentedUnsafeCheck::new)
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
