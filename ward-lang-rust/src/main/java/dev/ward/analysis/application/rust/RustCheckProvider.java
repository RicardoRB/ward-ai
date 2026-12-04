package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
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
import java.util.HashMap;
import java.util.Map;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    final Map<String, CheckFactory> all = new HashMap<>(first());
    all.putAll(second());
    return Map.copyOf(all);
  }

  private static Map<String, CheckFactory> first() {
    return Map.ofEntries(
        Map.entry(
            "rust-almost-swapped",
            toml -> new RustAlmostSwappedCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-bytes-count-to-len",
            toml -> new RustBytesCountToLenCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-get-first",
            toml -> new RustGetFirstCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-ifs-same-cond",
            toml -> new RustIfsSameCondCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-invalid-regex",
            toml -> new RustInvalidRegexCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-iter-count",
            toml -> new RustIterCountCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-iter-next-loop",
            toml -> new RustIterNextLoopCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-iter-next-slice",
            toml -> new RustIterNextSliceCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-iter-skip-next",
            toml -> new RustIterSkipNextCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry("rust-len-zero", toml -> new RustLenZeroCheck(TomlValues.required(toml, MESSAGE)))
    );
  }

  private static Map<String, CheckFactory> second() {
    return Map.ofEntries(
        Map.entry(
            "rust-let-underscore-lock",
            toml -> new RustLetUnderscoreLockCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-map-clone",
            toml -> new RustMapCloneCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-map-unwrap-or",
            toml -> new RustMapUnwrapOrCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-missing-comma",
            toml -> new RustMissingCommaCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-never-loop",
            toml -> new RustNeverLoopCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-out-of-bounds-indexing",
            toml -> new RustOutOfBoundsIndexingCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-redundant-closure",
            toml -> new RustRedundantClosureCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-suspicious-open-options",
            toml -> new RustSuspiciousOpenOptionsCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-suspicious-splitn",
            toml -> new RustSuspiciousSplitnCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-undocumented-unsafe",
            toml -> new RustUndocumentedUnsafeCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry("rust-unit-cmp", toml -> new RustUnitCmpCheck(TomlValues.required(toml, MESSAGE)))
    );
  }
}
