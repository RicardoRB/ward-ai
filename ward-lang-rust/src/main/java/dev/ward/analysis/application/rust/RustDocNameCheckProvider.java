package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rule.check.RuleCheck;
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
import java.util.function.BiFunction;
import java.util.function.Function;

/** The declarative checks of the Rust doc, naming, attribute, literal and item rules. */
public final class RustDocNameCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";
  private static final String LINT = "lint";
  private static final String THRESHOLD = "threshold";
  private static final String MAX = "max";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        messageOnly("rust-assert-message", RustAssertCheck::new),
        messageLint("rust-attached", RustAttachedCheck::new),
        messageLint("rust-attribute", RustAttributeCheck::new),
        messageOnly("rust-bitwise-operand", RustBitwiseOperandCheck::new),
        withThreshold(
            "rust-cognitive-complexity",
            (message, threshold) -> new RustCognitiveComplexityCheck(message, threshold)
        ),
        messageLint("rust-doc", RustDocCheck::new),
        messageLint("rust-exported", RustExportedCheck::new),
        messageLint("rust-item", RustItemCheck::new),
        Map.entry(
            "rust-literal",
            toml -> new RustLiteralCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT),
                TomlValues.optionalInteger(toml, THRESHOLD, 0)
            )
        ),
        messageOnly("rust-missing-docs", RustMissingDocsCheck::new),
        Map.entry(
            "rust-name",
            toml -> new RustNameCheck(
                TomlValues.required(toml, MESSAGE),
                TomlValues.required(toml, LINT),
                TomlValues.optionalInteger(toml, MAX, 0)
            )
        ),
        withThreshold(
            "rust-type-complexity",
            (message, threshold) -> new RustTypeComplexityCheck(message, threshold)
        )
    );
  }

  /** A check that is built from the message of its rule. */
  private static Map.Entry<String, CheckFactory> messageOnly(
      final String name,
      final Function<String,
      RuleCheck> create
  ) {
    return Map.entry(name, toml -> create.apply(TomlValues.required(toml, MESSAGE)));
  }

  /** A check that is built from the message and the lint name of its rule. */
  private static Map.Entry<String, CheckFactory> messageLint(
      final String name,
      final BiFunction<String,
      String,
      RuleCheck> create
  ) {
    return Map.entry(
        name,
        toml -> create.apply(TomlValues.required(toml, MESSAGE), TomlValues.required(toml, LINT))
    );
  }

  /** A check that is built from the message and the threshold of its rule. */
  private static Map.Entry<String, CheckFactory> withThreshold(
      final String name,
      final BiFunction<String,
      Integer,
      RuleCheck> create
  ) {
    return Map.entry(
        name,
        toml -> create.apply(
            TomlValues.required(toml, MESSAGE),
            TomlValues.optionalInteger(toml, THRESHOLD, 0)
        )
    );
  }
}
