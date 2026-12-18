import com.google.errorprone.annotations.FormatMethod;
import com.google.errorprone.annotations.FormatString;

class Logging {
  @FormatMethod
  static String log(@FormatString String format, Object... args) {
    return String.format(format, args);
  }

  static String fixed(String format, Object... args) {
    return String.format("%s", args);
  }

  static String other(String text, Object... args) {
    return String.format(text.trim(), args);
  }
}
