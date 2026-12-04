package dev.ward.analysis.domain.rust;

import java.util.List;
import java.util.regex.Pattern;

/**
 * Reports {@code receiver.get(i).unwrap()} and {@code receiver.get_mut(i).unwrap()}, where the
 * receiver is a slice, array, {@code Vec} or {@code VecDeque} and the index is a name or an integer
 * literal: indexing, {@code receiver[i]}, panics the same way. A receiver of another type, or of a
 * type the file does not state, is left alone.
 */
public final class RustGetUnwrapCheck extends RustReceiverCheck {
  private static final Pattern CALL =
      Pattern.compile("^([A-Za-z_]\\w*)((?:\\.\\w+)*)\\.get(?:_mut)?\\(\\w+\\)\\.unwrap\\(\\)$");

  /** Creates the check with the message of each finding. */
  public RustGetUnwrapCheck(final String message) {
    super(message, List.of(CALL), receiver -> RustTypeNames.SEQUENCE.equals(receiver.type()));
  }
}
