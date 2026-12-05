package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import dev.ward.analysis.domain.rust.RustAlmostSwappedCheck;
import dev.ward.analysis.domain.rust.RustBytesCountToLenCheck;
import dev.ward.analysis.domain.rust.RustGetFirstCheck;
import dev.ward.analysis.domain.rust.RustIfsSameCondCheck;
import dev.ward.analysis.domain.rust.RustInvalidRegexCheck;
import dev.ward.analysis.domain.rust.RustIterCountCheck;
import dev.ward.analysis.domain.rust.RustIterNextLoopCheck;
import dev.ward.analysis.domain.rust.RustIterNextSliceCheck;
import dev.ward.analysis.domain.rust.RustIterSkipNextCheck;
import dev.ward.analysis.domain.rust.RustLenZeroCheck;
import dev.ward.analysis.domain.rust.RustLetUnderscoreLockCheck;
import dev.ward.analysis.domain.rust.RustMapCloneCheck;
import dev.ward.analysis.domain.rust.RustMapUnwrapOrCheck;
import dev.ward.analysis.domain.rust.RustMissingCommaCheck;
import dev.ward.analysis.domain.rust.RustNeverLoopCheck;
import dev.ward.analysis.domain.rust.RustOutOfBoundsIndexingCheck;
import dev.ward.analysis.domain.rust.RustRedundantClosureCheck;
import dev.ward.analysis.domain.rust.RustSuspiciousOpenOptionsCheck;
import dev.ward.analysis.domain.rust.RustSuspiciousSplitnCheck;
import dev.ward.analysis.domain.rust.RustUndocumentedUnsafeCheck;
import dev.ward.analysis.domain.rust.RustUnitCmpCheck;
import java.util.Map;
import java.util.function.Function;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        entry("rust-almost-swapped", RustAlmostSwappedCheck::new),
        entry("rust-bytes-count-to-len", RustBytesCountToLenCheck::new),
        entry("rust-get-first", RustGetFirstCheck::new),
        entry("rust-ifs-same-cond", RustIfsSameCondCheck::new),
        entry("rust-invalid-regex", RustInvalidRegexCheck::new),
        entry("rust-iter-count", RustIterCountCheck::new),
        entry("rust-iter-next-loop", RustIterNextLoopCheck::new),
        entry("rust-iter-next-slice", RustIterNextSliceCheck::new),
        entry("rust-iter-skip-next", RustIterSkipNextCheck::new),
        entry("rust-len-zero", RustLenZeroCheck::new),
        entry("rust-let-underscore-lock", RustLetUnderscoreLockCheck::new),
        entry("rust-map-clone", RustMapCloneCheck::new),
        entry("rust-map-unwrap-or", RustMapUnwrapOrCheck::new),
        entry("rust-missing-comma", RustMissingCommaCheck::new),
        entry("rust-never-loop", RustNeverLoopCheck::new),
        entry("rust-out-of-bounds-indexing", RustOutOfBoundsIndexingCheck::new),
        entry("rust-redundant-closure", RustRedundantClosureCheck::new),
        entry("rust-suspicious-open-options", RustSuspiciousOpenOptionsCheck::new),
        entry("rust-suspicious-splitn", RustSuspiciousSplitnCheck::new),
        entry("rust-undocumented-unsafe", RustUndocumentedUnsafeCheck::new),
        entry("rust-unit-cmp", RustUnitCmpCheck::new)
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
