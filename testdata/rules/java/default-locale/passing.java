import java.text.NumberFormat;
import java.text.SimpleDateFormat;
import java.util.Locale;

class Locales {
  String one(int n) {
    return String.format(Locale.ROOT, "%d", n);
  }

  void three(int n) {
    System.out.printf(Locale.ROOT, "%d%n", n);
  }

  Object four() {
    return new SimpleDateFormat("yyyy", Locale.ROOT);
  }

  Object five() {
    return NumberFormat.getInstance(Locale.ROOT);
  }
}
