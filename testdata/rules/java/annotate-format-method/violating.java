import com.google.errorprone.annotations.FormatMethod;

class Logging {
  static String log(String format, Object... args) {
    return String.format(format, args);
  }
}
