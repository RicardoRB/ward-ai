import java.time.Instant;
import java.util.function.Supplier;

class Passing {
  static final Supplier<Instant> NOW = () -> Instant.now();
  final long created = System.currentTimeMillis();
  static final long FIXED = 1_000L;
  static final Object HOLDER = new Object() {
    final long at = System.nanoTime();
  };

  long elapsed() {
    return System.currentTimeMillis() - created;
  }

  // static final long STARTED = System.currentTimeMillis();
  static final String NOTE = "static final long STARTED = System.currentTimeMillis();";
}

class Local {
  static class System {
    static long currentTimeMillis() {
      return 0;
    }
  }

  static final long STARTED = System.currentTimeMillis();
}
