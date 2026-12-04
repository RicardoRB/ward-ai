package dev.ward.analysis.domain.rust;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** The digit-group scan of a number literal: what is wrong with how its digits are grouped. */
final class RustLiteralGroups {
  private static final int UNREADABLE_AFTER = 5;
  private static final int LARGEST_GROUP = 4;
  private static final int[] UUID_GROUPS = {8, 4, 4, 4, 12};

  private RustLiteralGroups() {}

  /** What the digit-group scan can find wrong with a literal. */
  enum Warning {
    INCONSISTENT,
    LARGE,
    UNUSUAL,
    UNREADABLE
  }

  /** The groups of digits of one part, or the warning the scan raised. */
  private record Groups(Warning warning, int size) {
    static Groups ungrouped() {
      return new Groups(null, 0);
    }
  }

  /** The warning that the digit groups of the literal raise, or null when they are fine. */
  static Warning warning(final RustLiteralParts parts) {
    if (uuid(parts)) {
      return null;
    }
    final Groups integral = groups(lengths(parts.integer(), false), parts.radix());
    if (integral.warning() != null || parts.fraction() == null) {
      return integral.warning();
    }
    final Groups fractional = groups(lengths(parts.fraction(), true), parts.radix());
    if (fractional.warning() != null) {
      return fractional.warning();
    }
    return consistent(integral.size(), fractional.size(), parts) ? null : Warning.INCONSISTENT;
  }

  private static boolean consistent(
      final int integral,
      final int fractional,
      final RustLiteralParts parts
  ) {
    if (integral == 0 && fractional == 0) {
      return true;
    }
    if (fractional == 0) {
      return parts.fraction().length() <= integral;
    }
    if (integral == 0) {
      return parts.integer().length() <= fractional;
    }
    return integral == fractional;
  }

  private static List<Integer> lengths(final String digits, final boolean reverse) {
    final List<Integer> sizes = new ArrayList<>();
    for (final String group : digits.split("_", -1)) {
      sizes.add(group.length());
    }
    if (reverse) {
      Collections.reverse(sizes);
    }
    return sizes;
  }

  private static Groups groups(final List<Integer> sizes, final int radix) {
    final int first = sizes.get(0);
    final List<Integer> rest = sizes.subList(1, sizes.size());
    final boolean grouped = !rest.isEmpty();
    if ((radix == RustLiteralParts.OCTAL || radix == RustLiteralParts.HEX) && grouped
        && irregular(first, rest)) {
      return new Groups(Warning.UNUSUAL, 0);
    }
    if (radix == RustLiteralParts.DECIMAL_RADIX && grouped) {
      return decimalGroups(first, rest);
    }
    final boolean readable = radix != RustLiteralParts.BINARY || rest.isEmpty();
    return first > UNREADABLE_AFTER && readable
        ? new Groups(Warning.UNREADABLE, 0)
        : Groups.ungrouped();
  }

  /** Whether the groups after the first differ in size, or the first is longer than the rest. */
  private static boolean irregular(final int first, final List<Integer> rest) {
    final int second = rest.get(0);
    return rest.stream().skip(1).anyMatch(size -> size != second) || first > second;
  }

  private static Groups decimalGroups(final int first, final List<Integer> rest) {
    if (irregular(first, rest)) {
      return new Groups(Warning.INCONSISTENT, 0);
    }
    final int second = rest.get(0);
    return second > LARGEST_GROUP ? new Groups(Warning.LARGE, 0) : new Groups(null, second);
  }

  private static boolean uuid(final RustLiteralParts parts) {
    if (parts.radix() != RustLiteralParts.HEX || parts.fraction() != null) {
      return false;
    }
    final List<Integer> sizes = lengths(parts.integer(), false);
    if (sizes.size() != UUID_GROUPS.length) {
      return false;
    }
    for (int at = 0; at < UUID_GROUPS.length; at++) {
      if (sizes.get(at) != UUID_GROUPS[at]) {
        return false;
      }
    }
    return true;
  }
}
