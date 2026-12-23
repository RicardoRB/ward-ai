import java.util.Arrays;
import java.util.List;

final class Lists {
  List<String> pair() {
    return Arrays.asList(new String[] {"a", "b"});
  }
}

final class Spread {
  static void some(Object... values) {}

  static void other(String value) {}

  void run(String word) {
    some(new Object[] {word, null});
  }
}
