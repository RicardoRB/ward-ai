package dev.ward.infrastructure.cli.gate;

import dev.ward.domain.gate.GateFindings;
import dev.ward.domain.gate.ScopeCounts;
import org.apache.fory.json.annotation.JsonType;

/**
 * The extracted findings of one check by scope, in the report schema: how many lie in production
 * code and how many in test code or fixtures. They count every extracted finding, not only the
 * ones the report lists.
 *
 * @param production findings in production code
 * @param test findings in test paths
 */
@JsonType
public record ScopeCountsDto(int production, int test) {
  /** Returns the counts of {@code findings}, or {@code null} when it has none. */
  static ScopeCountsDto of(final GateFindings findings) {
    final ScopeCounts counts = findings.scopeCounts();
    return counts.total() == 0 ? null : new ScopeCountsDto(counts.production(), counts.test());
  }
}
