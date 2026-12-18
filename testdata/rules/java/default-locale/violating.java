import java.text.NumberFormat;
import java.text.SimpleDateFormat;

class Locales {
  String one(int n) {
    return String.format("%d", n);
  }

  String two(int n) {
    return "%d".formatted(n);
  }

  void three(int n) {
    System.out.printf("%d%n", n);
  }

  Object four() {
    return new SimpleDateFormat("yyyy");
  }

  Object five() {
    return NumberFormat.getInstance();
  }
}
