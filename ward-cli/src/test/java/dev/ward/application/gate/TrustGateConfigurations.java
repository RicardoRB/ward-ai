package dev.ward.application.gate;

import dev.ward.domain.config.DependencyTrustOptions;
import dev.ward.domain.config.GateConfiguration;
import java.util.List;
import java.util.Set;

/** The {@code dependency-trust} gate configuration of the gate tests. */
final class TrustGateConfigurations {
  private TrustGateConfigurations() {}

  static GateConfiguration of(final DependencyTrustOptions options) {
    return new GateConfiguration(
        "dependency-trust",
        "dependency-trust",
        true,
        List.of(),
        Set.of("ci"),
        null,
        null,
        null,
        null,
        null,
        null,
        List.of(),
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        options,
        null,
        null,
        null,
        true,
        false
    );
  }
}
