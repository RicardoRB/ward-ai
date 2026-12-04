package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.SourceUnit;
import java.util.List;
import java.util.logging.Level;
import java.util.logging.Logger;
import java.util.regex.Pattern;

/**
 * Tells vendored and minified sources from the project's own: a copy of another project under
 * {@code vendor/}, {@code third_party/} and similar folders, or a minified script. The gates that
 * read source units leave them out, because the project does not edit them.
 */
final class VendoredSources {
  private static final Logger LOGGER = Logger.getLogger(VendoredSources.class.getName());

  /**
   * A copied-in folder holding a script or Python file. Only those languages vendor sources this
   * way; in Java, Kotlin, C# or Swift a {@code vendor} folder is a package of the project's own.
   */
  private static final Pattern VENDORED =
      Pattern.compile(
          "(^|/)(vendor|vendors|third_party|third-party|thirdparty|bower_components)/"
              + ".*\\.(?:[cm]?[jt]sx?|py)$"
              + "|\\.min\\.[cm]?js$"
      );

  private VendoredSources() {}

  /**
   * The source units of a project apart from its vendored ones.
   *
   * @param kept the project's own units, in the order given
   * @param skipped how many vendored or minified units were left out
   */
  record Split(List<SourceUnit> kept, int skipped) {
    /** Copies the kept units. */
    Split {
      kept = List.copyOf(kept);
    }
  }

  /** Tells whether the project-relative {@code path} is vendored or minified. */
  static boolean isVendored(final String path) {
    return VENDORED.matcher(path).find();
  }

  /** Splits {@code units} into the project's own and the count of vendored ones. */
  static Split split(final List<SourceUnit> units) {
    final List<SourceUnit> kept =
        units.stream().filter(unit -> !isVendored(unit.path())).toList();
    final int skipped = units.size() - kept.size();
    if (skipped > 0 && LOGGER.isLoggable(Level.FINE)) {
      LOGGER.fine("event=vendored-skipped files=" + skipped);
    }
    return new Split(kept, skipped);
  }

  /** The units of {@code units} that are the project's own. */
  static List<SourceUnit> own(final List<SourceUnit> units) {
    return split(units).kept();
  }
}
