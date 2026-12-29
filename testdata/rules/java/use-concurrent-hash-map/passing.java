import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentMap;

class Sample {
  private ConcurrentMap<String, Integer> counts = new java.util.concurrent.ConcurrentHashMap<>();
  private java.util.HashMap<String, Integer> plain = new java.util.HashMap<>();
  private Map<String, Integer> untouched = new HashMap<>();
  public static final Map<String, Integer> EMPTY = new HashMap<>();

  void run(Map<String, String> parameter) {
    plain.put("a", 1);
    counts.put("a", untouched.getOrDefault("a", EMPTY.size()));
    // Map<String, String> hidden = null;
    String text = "untouched.put(1, 2);";
  }
}

class Other {
  private java.util.Map<String, String> declared;
  private final java.util.Map<String, String> viaCall = load();
  private final java.util.Map<String, String> shared = new java.util.concurrent.ConcurrentHashMap<>();

  void run(java.util.List<String> names) {
    declared.put("a", "b");
    viaCall.put("a", "b");
    shared.put("a", "b");
    java.util.Map<String, String> single = java.util.Collections.singletonMap("a", "b");
    java.util.Map<String, String> wrapped = wrap(new java.util.HashMap<>());
    java.util.Map<String, String> plainLocal = new java.util.HashMap<>();
    plainLocal.put("a", "b");
    java.util.Map<String, String> imported = new ConcurrentHashMap<>();
  }
}

class Tables {
  private static final Map<String, Integer> SIZES = new HashMap<>();
  private static final Map<String, Integer> RANKS = new HashMap<>();
  private static final Map<Integer, String> NAMES = new HashMap<>();
  private static final Map<String, Integer> CODES = new HashMap<>();

  static {
    SIZES.put("small", 1);
    Map<String, Integer> ranks = Tables.RANKS;
    ranks.put("first", 1);
    for (int i = 0; i < 4; i++) {
      NAMES.put(i, "item" + i);
    }
    List.of("a", "b").forEach(code -> CODES.put(code, code.length()));
    fill(2);
  }

  private static void fill(int from) {
    addOne(from);
  }

  private static void addOne(int value) {
    CODES.put("extra", value);
    if (value > 0) {
      addOne(value - 1);
    }
  }

  static Integer size(String name) {
    return SIZES.get(name) + RANKS.get(name) + NAMES.size() + CODES.get(name);
  }
}

class Holder {
  static final class Lookup {
    static final Map<String, String> BY_NAME = new HashMap<>();

    static {
      BY_NAME.put("a", "A");
    }
  }

  String find(String name) {
    return Lookup.BY_NAME.get(name);
  }
}

class Built {
  private final Map<String, Integer> positions = new HashMap<>();
  private final Map<String, Integer> widths = new HashMap<>();
  private final Map<String, Integer> depths = new HashMap<>();

  {
    depths.put("root", 0);
  }

  Built(List<String> columns) {
    for (String column : columns) {
      positions.put(column, positions.size());
    }
    this.measure(columns);
  }

  private void measure(List<String> columns) {
    columns.forEach(column -> widths.put(column, column.length()));
  }

  int total(String column) {
    return positions.get(column) + widths.get(column) + depths.get(column);
  }
}

class Guarded {
  private final Map<String, Integer> pending = new HashMap<>();
  private static final Map<String, Integer> TOTALS = new HashMap<>();
  private final Object lock = new Object();
  private final Map<String, Integer> running = new HashMap<>();

  synchronized void add(String key) {
    pending.put(key, 1);
  }

  int count() {
    synchronized (this) {
      Map<String, Integer> view = pending;
      return view.size();
    }
  }

  static synchronized void total(String key) {
    TOTALS.put(key, 1);
  }

  static int totals() {
    synchronized (Guarded.class) {
      return TOTALS.size();
    }
  }

  void start(String key) {
    synchronized (lock) {
      running.put(key, 1);
    }
  }

  void stop(String key) {
    synchronized (this.lock) {
      running.keySet().remove(key);
    }
  }
}

class Shadowed {
  private final Map<String, String> defaults = new HashMap<>();

  void copy(Map<String, String> defaults) {
    defaults.put("a", "b");
  }

  void build() {
    Map<String, String> defaults = new HashMap<>();
    defaults.put("a", "b");
  }

  String read() {
    return defaults.get("a");
  }

  class Inner {
    private final StringBuilder defaults = new StringBuilder();

    void reset() {
      defaults.replace(0, 1, "");
    }
  }
}

class Remembered {
  private final Map<String, String> entries = new HashMap<>();
  private final Map<String, String> referenced = new HashMap<>();

  Remembered(List<String> names, Map<String, String> source) {
    names.forEach(this::remember);
    source.forEach(referenced::put);
  }

  private void remember(String name) {
    entries.put(name, name);
  }
}

class LockedCallbacks {
  private final Map<String, Integer> totals = new HashMap<>();

  void add(List<String> keys) {
    synchronized (this) {
      keys.forEach(key -> totals.merge(key, 1, Integer::sum));
    }
  }

  synchronized int size() {
    return totals.size();
  }
}

class SharedLocks {
  private static final Map<String, Integer> BY_FIELD = new HashMap<>();
  private static final Map<String, Integer> BY_CLASS = new HashMap<>();
  private static final Object LOCK = new Object();
  private final Map<String, Integer> byOuter = new HashMap<>();

  void first(String key) {
    synchronized (LOCK) {
      BY_FIELD.put(key, 1);
    }
  }

  int size() {
    synchronized (SharedLocks.LOCK) {
      return BY_FIELD.size();
    }
  }

  void second(String key) {
    synchronized (SharedLocks.class) {
      BY_CLASS.put(key, 1);
    }
  }

  static synchronized int classes() {
    return BY_CLASS.size();
  }

  class Entry {
    void add(String key) {
      synchronized (SharedLocks.this) {
        byOuter.put(key, 1);
      }
    }
  }
}

class Filled {
  private static final Map<String, Integer> SIZES = new HashMap<>();
  private static final Map<String, Integer> READ = new HashMap<>();

  static {
    fill(SIZES, "a");
  }

  int total(String key) {
    return lookup(SIZES, key) + lookup(READ, key);
  }

  private static void fill(Map<String, Integer> target, String key) {
    target.put(key, 1);
  }

  private static int lookup(Map<String, Integer> source, String key) {
    return source.get(key);
  }
}
