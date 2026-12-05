package dev.ward.infrastructure.config;

import dev.ward.domain.config.WardException;
import dev.ward.domain.gate.SupportedQualityGates;
import org.tomlj.TomlTable;

/**
 * Parses {@code production-only} of a {@code ward} check, and rejects it on any other check. It is
 * {@code false} when the key is absent.
 */
final class TomlProductionOnlyParser {
  static final String KEY = "production-only";

  private TomlProductionOnlyParser() {}

  static boolean parse(final String where, final String type, final TomlTable gate) {
    if (!gate.contains(KEY)) {
      return false;
    }
    if (!SupportedQualityGates.ANALYSIS.equals(type)) {
      throw new WardException("'" + where + "." + KEY + "' is only supported for the ward check");
    }
    final Boolean value = gate.isBoolean(KEY) ? gate.getBoolean(KEY) : null;
    if (value == null) {
      throw new WardException("'" + where + "." + KEY + "' must be true or false");
    }
    return value;
  }
}
