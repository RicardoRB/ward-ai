package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rust.RustAlmostSwappedCheck;
import dev.ward.analysis.domain.rust.RustGetFirstCheck;
import dev.ward.analysis.domain.rust.RustIfsSameCondCheck;
import dev.ward.analysis.domain.rust.RustLenZeroCheck;
import dev.ward.analysis.domain.rust.RustMapCloneCheck;
import dev.ward.analysis.domain.rust.RustMissingCommaCheck;
import dev.ward.analysis.domain.rust.RustNeverLoopCheck;
import dev.ward.analysis.domain.rust.RustRedundantClosureCheck;
import dev.ward.analysis.domain.rust.RustUndocumentedUnsafeCheck;
import java.util.Map;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  @Override
  public Map<String, CheckFactory> checks() {
    return Map.of(
        "rust-almost-swapped",
        toml -> new RustAlmostSwappedCheck(TomlValues.required(toml, "message")),
        "rust-ifs-same-cond",
        toml -> new RustIfsSameCondCheck(TomlValues.required(toml, "message")),
        "rust-missing-comma",
        toml -> new RustMissingCommaCheck(TomlValues.required(toml, "message")),
        "rust-never-loop",
        toml -> new RustNeverLoopCheck(TomlValues.required(toml, "message")),
        "rust-undocumented-unsafe",
        toml -> new RustUndocumentedUnsafeCheck(TomlValues.required(toml, "message")),
        "rust-get-first",
        toml -> new RustGetFirstCheck(TomlValues.required(toml, "message")),
        "rust-len-zero",
        toml -> new RustLenZeroCheck(TomlValues.required(toml, "message")),
        "rust-map-clone",
        toml -> new RustMapCloneCheck(TomlValues.required(toml, "message")),
        "rust-redundant-closure",
        toml -> new RustRedundantClosureCheck(TomlValues.required(toml, "message"))
    );
  }
}
