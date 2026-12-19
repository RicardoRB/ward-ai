import java.util.List;
import java.util.function.Function;

final class Unused {
  Function<String, Integer> constant() {
    return text -> 1;
  }

  void swallow(Runnable task) {
    try {
      task.run();
    } catch (IllegalStateException failure) {
      System.out.println("failed");
    }
  }

  int count(List<String> items) {
    int total = 0;
    for (String item : items) {
      total++;
    }
    return total;
  }

  void cache() {
    String ignored = "x";
  }
}
