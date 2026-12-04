package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The lints about how a number literal is written: its digit groups, its suffix, and whether its
 * decimal form hides a better hexadecimal one. The {@code lint} option names which one runs.
 */
public final class RustLiteralCheck extends RustSyntaxCheck {
  private static final String INTEGER = "INTEGER_LITERAL";
  private static final String FLOAT = "FLOAT_LITERAL";
  private static final String INCONSISTENT = "inconsistent-digit-grouping";
  private static final String LARGE = "large-digit-groups";
  private static final String UNUSUAL = "unusual-byte-groupings";
  private static final String DECIMAL = "decimal-literal-representation";
  private static final String SEPARATED = "separated-literal-suffix";
  private static final String LOSSY = "lossy-float-literal";
  private static final List<String> LINTS =
      List.of(INCONSISTENT, LARGE, UNUSUAL, DECIMAL, SEPARATED, LOSSY);
  private static final Pattern SUFFIX = Pattern.compile("(?:[iu](?:8|16|32|64|128|size)|f32|f64)$");
  private static final Pattern INTEGER_SUFFIX = Pattern.compile("[iu](?:8|16|32|64|128|size)$");
  private static final Pattern POWER_ONE = Pattern.compile("[1248]0*");
  private static final Pattern POWER_ONE_LESS = Pattern.compile("[137F]F*");
  private static final Pattern ZEROS_AND_FS = Pattern.compile("[0F]*");
  private static final int DEFAULT_THRESHOLD = 16384;
  private static final int HEX = 16;
  private static final int OCTAL = 8;
  private static final int BINARY = 2;
  private static final int DECIMAL_RADIX = 10;
  private static final int UNREADABLE_AFTER = 5;
  private static final int LARGEST_GROUP = 4;
  private static final int SHORT_HEX = 4;
  private static final int[] UUID_GROUPS = {8, 4, 4, 4, 12};

  private final String lint;
  private final int threshold;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @param threshold the smallest value that {@code decimal-literal-representation} looks at, or
   *     zero for Clippy's default
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustLiteralCheck(final String message, final String lint, final int threshold) {
    super(message);
    if (!LINTS.contains(lint)) {
      throw new IllegalArgumentException("unknown literal lint: " + lint);
    }
    this.lint = lint;
    this.threshold = threshold > 0 ? threshold : DEFAULT_THRESHOLD;
  }

  /** What the digit-group scan can find wrong with a literal. */
  private enum Warning {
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

  /** A literal split into its radix, integer digits, fraction digits and suffix. */
  private record Parts(int radix, String integer, String fraction, String suffix) {}

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> INTEGER.equals(node.kind()) || FLOAT.equals(node.kind()))
        .filter(node -> reported(node.fields().getOrDefault("text", ""), FLOAT.equals(node.kind())))
        .map(SyntaxNode::span)
        .toList();
  }

  private boolean reported(final String text, final boolean floating) {
    final Parts parts = parts(text);
    return switch (lint) {
      case SEPARATED -> separated(text, parts);
      case DECIMAL -> !floating && decimal(parts);
      case LOSSY -> floating && lossy(parts);
      default -> warning(parts) == warningOf(lint);
    };
  }

  private static Warning warningOf(final String lint) {
    return switch (lint) {
      case INCONSISTENT -> Warning.INCONSISTENT;
      case LARGE -> Warning.LARGE;
      default -> Warning.UNUSUAL;
    };
  }

  private static boolean separated(final String text, final Parts parts) {
    final int at = text.length() - parts.suffix().length() - 1;
    return !parts.suffix().isEmpty() && at > 0 && text.charAt(at) == '_';
  }

  private static Parts parts(final String text) {
    final int radix = radix(text);
    final String body = radix == DECIMAL_RADIX ? text : text.substring(2);
    final Matcher match = (radix == HEX ? INTEGER_SUFFIX : SUFFIX).matcher(body);
    final String suffix = match.find() ? match.group() : "";
    String digits = body.substring(0, body.length() - suffix.length());
    if (digits.endsWith("_") && !suffix.isEmpty()) {
      digits = digits.substring(0, digits.length() - 1);
    }
    String fraction = null;
    if (radix == DECIMAL_RADIX) {
      digits = withoutExponent(digits);
      final int dot = digits.indexOf('.');
      if (dot >= 0) {
        fraction = digits.substring(dot + 1);
        digits = digits.substring(0, dot);
      }
    }
    return new Parts(radix, digits, fraction, suffix);
  }

  private static String withoutExponent(final String digits) {
    final int lower = digits.indexOf('e');
    final int upper = digits.indexOf('E');
    final int at = lower < 0 ? upper : upper < 0 ? lower : Math.min(lower, upper);
    return at < 0 ? digits : digits.substring(0, at);
  }

  private static int radix(final String text) {
    final String prefix = text.length() > 1 ? text.substring(0, 2).toLowerCase(Locale.ROOT) : "";
    return switch (prefix) {
      case "0x" -> HEX;
      case "0b" -> BINARY;
      case "0o" -> OCTAL;
      default -> DECIMAL_RADIX;
    };
  }

  private static Warning warning(final Parts parts) {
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

  private static boolean consistent(final int integral, final int fractional, final Parts parts) {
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
    if ((radix == OCTAL || radix == HEX) && !rest.isEmpty()) {
      final int second = rest.get(0);
      if (rest.stream().skip(1).anyMatch(size -> size != second) || first > second) {
        return new Groups(Warning.UNUSUAL, 0);
      }
    }
    if (radix == DECIMAL_RADIX && !rest.isEmpty()) {
      return decimalGroups(first, rest);
    }
    final boolean readable = radix != BINARY || rest.isEmpty();
    return first > UNREADABLE_AFTER && readable
        ? new Groups(Warning.UNREADABLE, 0)
        : Groups.ungrouped();
  }

  private static Groups decimalGroups(final int first, final List<Integer> rest) {
    final int second = rest.get(0);
    if (rest.stream().skip(1).anyMatch(size -> size != second) || first > second) {
      return new Groups(Warning.INCONSISTENT, 0);
    }
    return second > LARGEST_GROUP ? new Groups(Warning.LARGE, 0) : new Groups(null, second);
  }

  private static boolean uuid(final Parts parts) {
    if (parts.radix() != HEX || parts.fraction() != null) {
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

  private boolean decimal(final Parts parts) {
    if (parts.radix() != DECIMAL_RADIX || parts.integer().isEmpty()) {
      return false;
    }
    final BigInteger value = new BigInteger(parts.integer().replace("_", ""));
    return value.compareTo(BigInteger.valueOf(threshold)) >= 0
        && betterAsHex(value.toString(HEX).toUpperCase(Locale.ROOT));
  }

  private static boolean betterAsHex(final String digits) {
    final String first = digits.substring(0, 1);
    final String suffix = digits.substring(1);
    if (digits.length() == 1) {
      return "124837F".contains(digits);
    }
    if (digits.length() < SHORT_HEX) {
      return POWER_ONE.matcher(digits).matches() || POWER_ONE_LESS.matcher(digits).matches();
    }
    final String middle = digits.substring(1, digits.length() - 1);
    return "1248".contains(first) && middle.chars().allMatch(c -> c == '0')
        || "137F".contains(first) && middle.chars().allMatch(c -> c == 'F')
        || "7F".contains(first) && ZEROS_AND_FS.matcher(suffix).matches();
  }

  /** A whole-number float literal that its type cannot hold exactly. */
  private static boolean lossy(final Parts parts) {
    final boolean unsuffixed = parts.suffix().isEmpty();
    if (parts.radix() != DECIMAL_RADIX || parts.integer().isEmpty()) {
      return false;
    }
    final String fraction = parts.fraction() == null ? "" : parts.fraction().replace("_", "");
    if (!fraction.chars().allMatch(c -> c == '0')) {
      return false;
    }
    final String digits = parts.integer().replace("_", "").replaceFirst("^0+(?=.)", "");
    final BigDecimal exact = new BigDecimal(digits);
    if (!unsuffixed && "f32".equals(parts.suffix())) {
      final float value = Float.parseFloat(digits);
      return !Float.isInfinite(value) && !plain(Float.toString(value)).equals(digits);
    }
    final double value = Double.parseDouble(exact.toPlainString());
    return !Double.isInfinite(value) && !plain(Double.toString(value)).equals(digits);
  }

  private static String plain(final String shortest) {
    final String text = new BigDecimal(shortest).toPlainString();
    final int dot = text.indexOf('.');
    return dot < 0 ? text : text.substring(0, dot);
  }
}
