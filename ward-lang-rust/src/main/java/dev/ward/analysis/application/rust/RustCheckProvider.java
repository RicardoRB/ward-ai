package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rust.RustGetFirstCheck;
import dev.ward.analysis.domain.rust.RustInvalidRegexCheck;
import dev.ward.analysis.domain.rust.RustLenZeroCheck;
import dev.ward.analysis.domain.rust.RustMapCloneCheck;
import dev.ward.analysis.domain.rust.RustOutOfBoundsIndexingCheck;
import dev.ward.analysis.domain.rust.RustRedundantClosureCheck;
import java.util.Map;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  @Override
  public Map<String, CheckFactory> checks() {
    return Map.of(
        "rust-get-first",
        toml -> new RustGetFirstCheck(TomlValues.required(toml, "message")),
        "rust-invalid-regex",
        toml -> new RustInvalidRegexCheck(TomlValues.required(toml, "message")),
        "rust-len-zero",
        toml -> new RustLenZeroCheck(TomlValues.required(toml, "message")),
        "rust-map-clone",
        toml -> new RustMapCloneCheck(TomlValues.required(toml, "message")),
        "rust-out-of-bounds-indexing",
        toml -> new RustOutOfBoundsIndexingCheck(TomlValues.required(toml, "message")),
        "rust-redundant-closure",
        toml -> new RustRedundantClosureCheck(TomlValues.required(toml, "message"))
    );
  }
}
