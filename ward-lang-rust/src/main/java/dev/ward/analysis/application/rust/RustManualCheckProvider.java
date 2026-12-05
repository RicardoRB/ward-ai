package dev.ward.analysis.application.rust;

import dev.ward.analysis.application.rule.CheckFactory;
import dev.ward.analysis.application.rule.CheckProvider;
import dev.ward.analysis.application.rule.TomlValues;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import dev.ward.analysis.domain.rust.RustClampCheck;
import dev.ward.analysis.domain.rust.RustCounterLoopCheck;
import dev.ward.analysis.domain.rust.RustFindLoopCheck;
import dev.ward.analysis.domain.rust.RustForKvMapCheck;
import dev.ward.analysis.domain.rust.RustGetUnwrapCheck;
import dev.ward.analysis.domain.rust.RustLateInitCheck;
import dev.ward.analysis.domain.rust.RustLetAndReturnCheck;
import dev.ward.analysis.domain.rust.RustManualFlattenCheck;
import dev.ward.analysis.domain.rust.RustManualHashOneCheck;
import dev.ward.analysis.domain.rust.RustManualSwapCheck;
import dev.ward.analysis.domain.rust.RustManualWhileLetSomeCheck;
import dev.ward.analysis.domain.rust.RustRangeLoopCheck;
import dev.ward.analysis.domain.rust.RustRangePatternsCheck;
import dev.ward.analysis.domain.rust.RustSameItemPushCheck;
import dev.ward.analysis.domain.rust.RustSingleElementLoopCheck;
import dev.ward.analysis.domain.rust.RustStripCheck;
import dev.ward.analysis.domain.rust.RustWhileLetIteratorCheck;
import dev.ward.analysis.domain.rust.RustWhileLetLoopCheck;
import java.util.Map;
import java.util.function.Function;

/** The checks of the manual-* and loop lints (#682) that only Rust rules use. */
public final class RustManualCheckProvider implements CheckProvider {
  private static final String MESSAGE = "message";

  @Override
  public Map<String, CheckFactory> checks() {
    return Map.ofEntries(
        entry("rust-clamp", RustClampCheck::new),
        entry("rust-counter-loop", RustCounterLoopCheck::new),
        entry("rust-find-loop", RustFindLoopCheck::new),
        entry("rust-for-kv-map", RustForKvMapCheck::new),
        entry("rust-get-unwrap", RustGetUnwrapCheck::new),
        entry("rust-late-init", RustLateInitCheck::new),
        entry("rust-let-and-return", RustLetAndReturnCheck::new),
        entry("rust-manual-flatten", RustManualFlattenCheck::new),
        entry("rust-manual-hash-one", RustManualHashOneCheck::new),
        entry("rust-manual-swap", RustManualSwapCheck::new),
        entry("rust-manual-while-let-some", RustManualWhileLetSomeCheck::new),
        entry("rust-range-loop", RustRangeLoopCheck::new),
        entry("rust-range-patterns", RustRangePatternsCheck::new),
        entry("rust-same-item-push", RustSameItemPushCheck::new),
        entry("rust-single-element-loop", RustSingleElementLoopCheck::new),
        entry("rust-strip", RustStripCheck::new),
        entry("rust-while-let-iterator", RustWhileLetIteratorCheck::new),
        entry("rust-while-let-loop", RustWhileLetLoopCheck::new)
    );
  }

  private static Map.Entry<String, CheckFactory> entry(
      final String name,
      final Function<String,
      RuleCheck> constructor
  ) {
    return Map.entry(name, toml -> constructor.apply(TomlValues.required(toml, MESSAGE)));
  }
}
