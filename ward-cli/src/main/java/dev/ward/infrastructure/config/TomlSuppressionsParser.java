package dev.ward.infrastructure.config;

import dev.ward.domain.config.WardException;
import dev.ward.domain.gate.SupportedQualityGates;
import org.tomlj.TomlTable;

/**
 * Parses {@code honor-suppressions} of a {@code ward} or {@code vulnerabilities} check, and
 * rejects it on any other check. It is {@code true} when the key is absent.
 */
final class TomlSuppressionsParser {
  static final String KEY = "honor-suppressions";

  private TomlSuppressionsParser() {}

  static boolean parse(final String where, final String type, final TomlTable gate) {
    final boolean supported =
        SupportedQualityGates.ANALYSIS.equals(type)
            || SupportedQualityGates.VULNERABILITIES.equals(type);
    if (!gate.contains(KEY)) {
      return true;
    }
    if (!supported) {
      throw new WardException(
          "'"
              + where
              + "."
              + KEY
              + "' is only supported for the ward and vulnerabilities checks"
      );
    }
    final Boolean value = gate.isBoolean(KEY) ? gate.getBoolean(KEY) : null;
    if (value == null) {
      throw new WardException("'" + where + "." + KEY + "' must be true or false");
    }
    return value;
  }
}
