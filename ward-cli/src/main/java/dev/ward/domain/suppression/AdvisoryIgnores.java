package dev.ward.domain.suppression;

import java.nio.file.Path;
import java.util.List;

/** Port that reads the advisories a project ignores in its own configuration. */
@FunctionalInterface
public interface AdvisoryIgnores {
  /**
   * Returns the ignores of the project at {@code root}, from its root configuration and from the
   * one in {@code directory}, the project-relative folder of the file that declares the package. An
   * unreadable or invalid file ignores nothing.
   */
  List<AdvisoryIgnore> read(Path root, String directory);
}
