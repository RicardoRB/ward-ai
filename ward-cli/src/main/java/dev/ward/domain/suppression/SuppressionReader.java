package dev.ward.domain.suppression;

import java.util.List;

/**
 * Reads the suppressions that one tool's comments put in a source file. Each tool has its own
 * reader; a reader never honors a suppression that names no rule.
 */
public interface SuppressionReader {
  /** Returns whether this reader reads the suppression comments of {@code file}. */
  boolean reads(String file);

  /**
   * Returns the suppressions in {@code text}, the content of the project-relative {@code file}, one
   * per suppressed Ward rule.
   */
  List<Suppression> read(String file, String text);
}
