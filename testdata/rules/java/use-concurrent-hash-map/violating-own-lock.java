import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.locks.*;

class Guards {
  static final class ReentrantLock {
    void lock() {}

    void unlock() {}
  }

  private final ReentrantLock guard = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    guard.lock();
    try {
      entries.put(key, 1);
    } finally {
      guard.unlock();
    }
  }
}
