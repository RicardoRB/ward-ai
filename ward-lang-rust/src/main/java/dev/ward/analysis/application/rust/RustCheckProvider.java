package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rust.RustAlmostSwappedCheck;
import dev.ward.analysis.domain.rust.RustAttachedCheck;
import dev.ward.analysis.domain.rust.RustAssertCheck;
import dev.ward.analysis.domain.rust.RustAttributeCheck;
import dev.ward.analysis.domain.rust.RustBitwiseOperandCheck;
import dev.ward.analysis.domain.rust.RustCognitiveComplexityCheck;
import dev.ward.analysis.domain.rust.RustDocCheck;
import dev.ward.analysis.domain.rust.RustExportedCheck;
import dev.ward.analysis.domain.rust.RustGetFirstCheck;
import dev.ward.analysis.domain.rust.RustIfsSameCondCheck;
import dev.ward.analysis.domain.rust.RustInvalidRegexCheck;
import dev.ward.analysis.domain.rust.RustItemCheck;
import dev.ward.analysis.domain.rust.RustLenZeroCheck;
import dev.ward.analysis.domain.rust.RustLiteralCheck;
import dev.ward.analysis.domain.rust.RustMapCloneCheck;
import dev.ward.analysis.domain.rust.RustMissingCommaCheck;
import dev.ward.analysis.domain.rust.RustMissingDocsCheck;
import dev.ward.analysis.domain.rust.RustNameCheck;
import dev.ward.analysis.domain.rust.RustNeverLoopCheck;
import dev.ward.analysis.domain.rust.RustOutOfBoundsIndexingCheck;
import dev.ward.analysis.domain.rust.RustRedundantClosureCheck;
import dev.ward.analysis.domain.rust.RustTypeComplexityCheck;
import dev.ward.analysis.domain.rust.RustUndocumentedUnsafeCheck;
import java.util.Map;

/** The declarative checks that only Rust rules use. */
public final class RustCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        Map.entry(
            "rust-doc",
            toml -> new RustDocCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint")
            )
        ),
        Map.entry(
            "rust-literal",
            toml -> new RustLiteralCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint"),
                TomlValues.optionalInteger(toml, "threshold", 0)
            )
        ),
        Map.entry(
            "rust-attribute",
            toml -> new RustAttributeCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint")
            )
        ),
        Map.entry(
            "rust-item",
            toml -> new RustItemCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint")
            )
        ),
        Map.entry(
            "rust-name",
            toml -> new RustNameCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint"),
                TomlValues.optionalInteger(toml, "max", 0)
            )
        ),
        Map.entry(
            "rust-attached",
            toml -> new RustAttachedCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint")
            )
        ),
        Map.entry(
            "rust-exported",
            toml -> new RustExportedCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, "lint")
            )
        ),
        Map.entry(
            "rust-missing-docs",
            toml -> new RustMissingDocsCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-bitwise-operand",
            toml -> new RustBitwiseOperandCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-assert-message",
            toml -> new RustAssertCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-type-complexity",
            toml -> new RustTypeComplexityCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.optionalInteger(toml, "threshold", 0)
            )
        ),
        Map.entry(
            "rust-cognitive-complexity",
            toml -> new RustCognitiveComplexityCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.optionalInteger(toml, "threshold", 0)
            )
        ),
        Map.entry(
            "rust-almost-swapped",
            toml -> new RustAlmostSwappedCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-ifs-same-cond",
            toml -> new RustIfsSameCondCheck(TomlValues.required(toml, MESSAGE))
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
            "rust-undocumented-unsafe",
            toml -> new RustUndocumentedUnsafeCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-get-first",
            toml -> new RustGetFirstCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-invalid-regex",
            toml -> new RustInvalidRegexCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-len-zero",
            toml -> new RustLenZeroCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-map-clone",
            toml -> new RustMapCloneCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-out-of-bounds-indexing",
            toml -> new RustOutOfBoundsIndexingCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-redundant-closure",
            toml -> new RustRedundantClosureCheck(TomlValues.required(toml, MESSAGE))
        )
    );
  }
}
