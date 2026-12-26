import java.util.List;
import java.util.regex.Pattern;

class Passing {
  private static final Pattern DIGITS = Pattern.compile("[0-9]+");
  private Pattern cached;

  void each(List<String> lines) {
    for (String line : lines) {
      DIGITS.matcher(line).matches();
      lazy();
      byName(line);
      overloaded();
    }
    digits();
  }

  private Pattern digits() {
    return Pattern.compile("[0-9]+");
  }

  private void lazy() {
    cached = Pattern.compile("a+");
  }

  private Pattern byName(String name) {
    return Pattern.compile(name);
  }

  private Pattern overloaded() {
    return Pattern.compile("x");
  }

  private Pattern overloaded(int n) {
    return null;
  }
}
