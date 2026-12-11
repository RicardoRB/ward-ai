import java.util.concurrent.Callable;
import java.util.function.Supplier;

class Worker {
  String run(String key) {
    Callable<String> task = () -> {
      return null;
    };
    Supplier<String> other = new Supplier<>() {
      public String get() {
        return null;
      }
    };
    return key + task + other;
  }

  int size(String key) {
    return run(key).length();
  }
}
