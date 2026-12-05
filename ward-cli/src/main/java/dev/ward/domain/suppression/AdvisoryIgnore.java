package dev.ward.domain.suppression;

import java.time.LocalDate;
import java.util.List;
import java.util.Objects;
import java.util.Optional;

/**
 * An advisory the project chose to ignore.
 *
 * @param id the advisory id or alias it ignores
 * @param reason the reason it gives, empty when it gives none
 * @param until the day the ignore ends, empty when it never ends; the ignore does not hold on that day
 * @param origin the file that holds it
 */
public record AdvisoryIgnore(String id, String reason, Optional<LocalDate> until, String origin) {
  /**
   * Validates the fields.
   *
   * @throws NullPointerException if a field is missing
   */
  public AdvisoryIgnore {
    Objects.requireNonNull(id, "id");
    Objects.requireNonNull(reason, "reason");
    Objects.requireNonNull(until, "until");
    Objects.requireNonNull(origin, "origin");
  }

  /** Returns whether the ignore still holds on {@code today}: an expired one does not. */
  public boolean holdsOn(final LocalDate today) {
    return until.isEmpty() || today.isBefore(until.get());
  }

  /** Returns whether this ignore names one of the advisory {@code ids}. */
  public boolean names(final List<String> ids) {
    return ids.contains(id);
  }
}
