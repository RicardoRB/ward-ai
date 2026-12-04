package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rust.RustAssertCheck;
import dev.ward.analysis.domain.rust.RustAttachedCheck;
import dev.ward.analysis.domain.rust.RustAttributeCheck;
import dev.ward.analysis.domain.rust.RustBitwiseOperandCheck;
import dev.ward.analysis.domain.rust.RustCognitiveComplexityCheck;
import dev.ward.analysis.domain.rust.RustDocCheck;
import dev.ward.analysis.domain.rust.RustExportedCheck;
import dev.ward.analysis.domain.rust.RustItemCheck;
import dev.ward.analysis.domain.rust.RustLiteralCheck;
import dev.ward.analysis.domain.rust.RustMissingDocsCheck;
import dev.ward.analysis.domain.rust.RustNameCheck;
import dev.ward.analysis.domain.rust.RustTypeComplexityCheck;
import java.util.Map;

/** The declarative checks of the Rust doc, naming, attribute, literal and item rules. */
public final class RustDocNameCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";
  private static final String LINT = "lint";
  private static final String THRESHOLD = "threshold";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        Map.entry(
            "rust-assert-message",
            toml -> new RustAssertCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-attached",
            toml -> new RustAttachedCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT)
            )
        ),
        Map.entry(
            "rust-attribute",
            toml -> new RustAttributeCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT)
            )
        ),
        Map.entry(
            "rust-bitwise-operand",
            toml -> new RustBitwiseOperandCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-cognitive-complexity",
            toml -> new RustCognitiveComplexityCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.optionalInteger(toml, THRESHOLD, 0)
            )
        ),
        Map.entry(
            "rust-doc",
            toml -> new RustDocCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT)
            )
        ),
        Map.entry(
            "rust-exported",
            toml -> new RustExportedCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT)
            )
        ),
        Map.entry(
            "rust-item",
            toml -> new RustItemCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT)
            )
        ),
        Map.entry(
            "rust-literal",
            toml -> new RustLiteralCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT),
                TomlValues.optionalInteger(toml, THRESHOLD, 0)
            )
        ),
        Map.entry(
            "rust-missing-docs",
            toml -> new RustMissingDocsCheck(TomlValues.required(toml, MESSAGE))
        ),
        Map.entry(
            "rust-name",
            toml -> new RustNameCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT),
                TomlValues.optionalInteger(toml, "max", 0)
            )
        ),
        Map.entry(
            "rust-type-complexity",
            toml -> new RustTypeComplexityCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.optionalInteger(toml, THRESHOLD, 0)
            )
        )
    );
  }
}
