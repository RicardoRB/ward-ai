import java.util.HashMap;
import java.util.Map;

class Written {
  private Map<String, Integer> counts = new HashMap<>();

  void run(String word) {
    counts.merge(word, 1, Integer::sum);
    java.util.Map<String, String> local = new java.util.HashMap<>();
  }
}

class StaticRegistry {
  private static final Map<String, Runnable> HANDLERS = new HashMap<>();

  static void register(String name, Runnable handler) {
    StaticRegistry.HANDLERS.put(name, handler);
  }
}

class ThroughAlias {
  private static final Map<String, String> NAMES = new HashMap<>();

  static void add(String key) {
    Map<String, String> names = NAMES;
    names.putIfAbsent(key, key);
  }
}

class SharedHelper {
  private static final Map<String, Integer> CODES = new HashMap<>();

  static {
    load(1);
  }

  static void reload() {
    load(2);
  }

  private static void load(int version) {
    CODES.put("version", version);
  }
}

class ReadUnlocked {
  private final Map<String, Long> seen = new HashMap<>();

  synchronized void add(String key) {
    this.seen.put(key, 1L);
  }

  Long get(String key) {
    return seen.get(key);
  }
}

class TwoLocks {
  private final Map<String, Long> seen = new HashMap<>();
  private final Object other = new Object();

  synchronized void add(String key) {
    seen.put(key, 1L);
  }

  void drop(String key) {
    synchronized (other) {
      seen.remove(key);
    }
  }
}

class ThroughViews {
  private final Map<String, Long> open = new HashMap<>();
  private final Map<String, Long> done = new HashMap<>();

  void expire(long limit) {
    open.values().removeIf(at -> at < limit);
    done.keySet().clear();
  }
}

class ConstructorOfStatic {
  private static final Map<String, Object> INSTANCES = new HashMap<>();

  ConstructorOfStatic(String key) {
    INSTANCES.put(key, this);
  }
}

class Listener {
  private final Map<String, String> last = new HashMap<>();

  Runnable watch() {
    return new Runnable() {
      @Override
      public void run() {
        last.put("at", "now");
      }
    };
  }
}

class Referenced {
  private final Map<String, String> entries = new HashMap<>();

  void copy(Map<String, String> source) {
    source.forEach(entries::put);
  }
}

class Subscribed {
  private final Map<String, String> entries = new HashMap<>();

  Subscribed(EventBus bus) {
    bus.subscribe(this::remember);
  }

  private void remember(String name) {
    entries.put(name, name);
  }
}

class Callbacks {
  private final Map<String, String> events = new HashMap<>();
  private final Map<String, String> pairs = new HashMap<>();
  private static final Map<String, String> WARM = new HashMap<>();

  static {
    Tasks.submit(() -> WARM.put("a", "b"));
  }

  Callbacks(EventBus bus) {
    bus.subscribe(event -> events.put(event, event));
    bus.onPair(pairs::put);
  }
}

class DeferredUnderLock {
  private final Map<String, String> results = new HashMap<>();

  synchronized void load(java.util.concurrent.ExecutorService executor) {
    synchronized (this) {
      executor.submit(() -> results.put("a", "b"));
    }
  }
}

class PerInstanceLocks {
  private static final Map<String, Integer> BY_THIS = new HashMap<>();
  private static final Map<String, Integer> BY_METHOD = new HashMap<>();
  private static final Map<String, Integer> BY_FIELD = new HashMap<>();
  private final Object lock = new Object();

  void first(String key) {
    synchronized (this) {
      BY_THIS.put(key, 1);
    }
  }

  synchronized void second(String key) {
    BY_METHOD.put(key, 1);
  }

  void third(String key) {
    synchronized (lock) {
      BY_FIELD.put(key, 1);
    }
  }
}

class PassingLocks {
  private final Map<String, Integer> byParameter = new HashMap<>();
  private final Map<String, Integer> byLocal = new HashMap<>();
  private final Map<String, Integer> byNew = new HashMap<>();
  private final Map<String, Integer> byCall = new HashMap<>();
  private final Map<String, Integer> byInner = new HashMap<>();

  void first(Object guard) {
    synchronized (guard) {
      byParameter.put("a", 1);
    }
  }

  void second() {
    Object guard = new Object();
    synchronized (guard) {
      byLocal.put("a", 1);
    }
  }

  void third() {
    synchronized (new Object()) {
      byNew.put("a", 1);
    }
  }

  void fourth() {
    synchronized (guard()) {
      byCall.put("a", 1);
    }
  }

  class Entry {
    synchronized void add() {
      byInner.put("a", 1);
    }
  }
}

class Outer {
  static final class Lookup {
    private static final Map<String, String> BY_OUTER = new HashMap<>();
    private static final Map<String, String> BY_SIBLING = new HashMap<>();
    private static final Map<String, String> BY_STRANGER = new HashMap<>();
    private static final Map<String, String> UNLOCKED_READ = new HashMap<>();

    static synchronized void add(String name) {
      UNLOCKED_READ.put(name, name);
    }
  }

  static final class Sibling {
    void add(String name) {
      Lookup.BY_SIBLING.put(name, name);
    }
  }

  void add(String name) {
    Lookup.BY_OUTER.put(name, name);
  }
}

class Stranger {
  void add(String name) {
    Outer.Lookup.BY_STRANGER.put(name, name);
  }

  String read(String name) {
    return Outer.Lookup.UNLOCKED_READ.get(name);
  }
}

class HandedOver {
  private static final Map<String, Integer> COUNTS = new HashMap<>();
  private final Map<String, Integer> nested = new HashMap<>();

  void count(String key) {
    fill(COUNTS, key);
    this.forward(key, nested);
  }

  private static void fill(Map<String, Integer> target, String key) {
    target.put(key, 1);
  }

  private void forward(String key, Map<String, Integer> target) {
    fill(target, key);
  }
}

class LazyNested {
  private static final Map<String, String> ALIASES = new HashMap<>();

  static String find(String name) {
    return ALIASES.get(name);
  }

  static final class Loader {
    static {
      ALIASES.put("a", "b");
    }
  }
}
