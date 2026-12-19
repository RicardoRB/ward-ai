import java.util.List;
import java.util.function.Function;

final class Used {
  Function<String, Integer> length() {
    return text -> text.length();
  }

  Function<String, Integer> already() {
    return _ -> 1;
  }

  void rethrow(Runnable task) {
    try {
      task.run();
    } catch (IllegalStateException failure) {
      throw new IllegalArgumentException(failure);
    }
  }

  int total(List<String> items, int unusedParameter) {
    int sum = 0;
    for (String item : items) {
      sum += item.length();
    }
    int last;
    last = sum;
    return last;
  }
}
