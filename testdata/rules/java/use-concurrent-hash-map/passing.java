import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReadWriteLock;
import java.util.concurrent.locks.ReentrantLock;
import java.util.concurrent.locks.ReentrantReadWriteLock;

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

class LockedByField {
  private final Lock lock = new ReentrantLock();
  private final ReentrantLock other = new ReentrantLock();
  private final java.util.concurrent.locks.Lock written = new ReentrantLock();
  private final Map<String, Integer> plain = new HashMap<>();
  private final Map<String, Integer> byThis = new HashMap<>();
  private final Map<String, Integer> qualified = new HashMap<>();

  void put(String key) {
    lock.lock();
    try {
      plain.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int get(String key) throws InterruptedException {
    lock.lockInterruptibly();
    int before = plain.size();
    try {
      return plain.get(key) + before;
    } catch (RuntimeException e) {
      plain.remove(key);
      throw e;
    } finally {
      plain.remove("last");
      lock.unlock();
    }
  }

  void first(String key) {
    this.other.lock();
    try {
      for (int i = 0; i < 2; i++) {
        byThis.put(key, i);
      }
    } finally {
      this.other.unlock();
    }
  }

  int second(List<String> keys) {
    other.lock();
    try {
      keys.forEach(key -> byThis.put(key, 1));
      return byThis.size();
    } finally {
      other.unlock();
    }
  }

  void third(String key) {
    written.lock();
    try {
      qualified.put(key, 1);
    } finally {
      written.unlock();
    }
  }

  Runnable fourth(String key) {
    return () -> {
      written.lock();
      try {
        qualified.remove(key);
      } finally {
        written.unlock();
      }
    };
  }
}

class LockedInsideTry {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> inside = new HashMap<>();
  private final Map<String, Integer> attempted = new HashMap<>();

  void add(String key) {
    try {
      lock.lock();
      inside.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() throws InterruptedException {
    try {
      lock.lockInterruptibly();
      return inside.size();
    } finally {
      lock.unlock();
    }
  }

  void offer(String key) {
    if (lock.tryLock()) {
      try {
        attempted.put(key, 1);
      } finally {
        lock.unlock();
      }
    }
  }

  int poll(String key) throws InterruptedException {
    if (this.lock.tryLock(1, TimeUnit.SECONDS)) {
      try {
        return attempted.get(key);
      } finally {
        this.lock.unlock();
      }
    } else {
      return 0;
    }
  }
}

class LockedOutside {
  private static final Lock LOCK = new ReentrantLock();
  private static final Map<String, Integer> REGISTRY = new HashMap<>();
  private final Lock mine = new ReentrantLock();
  private final Map<String, Integer> byOuter = new HashMap<>();

  static void register(String key) {
    LOCK.lock();
    try {
      REGISTRY.put(key, 1);
    } finally {
      LockedOutside.LOCK.unlock();
    }
  }

  class Entry {
    void add(String key) {
      LockedOutside.LOCK.lock();
      try {
        REGISTRY.put(key, 2);
      } finally {
        LOCK.unlock();
      }
      LockedOutside.this.mine.lock();
      try {
        byOuter.put(key, 1);
      } finally {
        mine.unlock();
      }
    }
  }
}

class LockedByReadWrite {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final ReentrantReadWriteLock split = new ReentrantReadWriteLock();
  private final Lock read = split.readLock();
  private final ReentrantReadWriteLock.WriteLock write = this.split.writeLock();
  private final Map<String, Integer> sides = new HashMap<>();
  private final Map<String, Integer> aliased = new HashMap<>();

  void put(String key) {
    rw.writeLock().lock();
    try {
      sides.put(key, 1);
    } finally {
      rw.writeLock().unlock();
    }
  }

  int get(String key) {
    this.rw.readLock().lock();
    try {
      return sides.get(key);
    } finally {
      rw.readLock().unlock();
    }
  }

  void add(String key) {
    write.lock();
    try {
      aliased.put(key, 1);
    } finally {
      write.unlock();
    }
  }

  int count() {
    read.lock();
    try {
      return aliased.size();
    } finally {
      read.unlock();
    }
  }

  int direct() {
    split.readLock().lock();
    try {
      return aliased.size();
    } finally {
      split.readLock().unlock();
    }
  }
}

class OwnedByOneCaller {
  private final Map<String, Integer> counts = new HashMap<>();

  void add(String word) {
    counts.merge(word, 1, Integer::sum);
  }

  void expire() {
    counts.values().removeIf(count -> count < 1);
    counts.keySet().clear();
  }
}

@Entity
class Record {
  private Map<String, String> parts = new HashMap<>();

  void fill(Map<String, String> source) {
    source.forEach(parts::put);
  }
}

class Starter {
  private final Map<String, Runnable> children = new HashMap<>();
  private boolean started;

  void add(String key, Runnable child) {
    synchronized (this) {
      if (started) {
        throw new IllegalStateException("started");
      }
      children.put(key, child);
    }
  }

  int count() {
    return children.size();
  }
}

class Registry {
    private final Map<String, String> held = new HashMap<>();

    synchronized void add(String key) {
        if (isStarted()) {
            throw new IllegalStateException();
        }
        held.put(key, key);
    }

    String find(String key) {
        return held.get(key);
    }

    boolean isStarted() {
        return false;
    }
}

class Named {
    private final Map<String, String> held = new HashMap<>();

    void put(String key) {
        held.put(Thread.currentThread().getName(), key);
    }
}

class Plain {
    private final Map<String, Integer> held = new HashMap<>();
    private final Map<String, String> other = new java.util.TreeMap<>();
    private final String kind = "ConcurrentHashMap";

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Counted {
    private final Map<String, java.util.concurrent.atomic.AtomicInteger> held = new HashMap<String, java.util.concurrent.atomic.AtomicInteger>();

    void put(String key) {
        held.put(key, new java.util.concurrent.atomic.AtomicInteger());
    }

    java.util.concurrent.atomic.AtomicInteger get(String key) {
        return held.get(key);
    }
}

class Counting {
    private static final java.util.concurrent.ConcurrentMap<String, String> SEEN = new java.util.concurrent.ConcurrentHashMap<>();
    private final Map<String, Integer> held = new HashMap<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Options {
    static final Options DEFAULTS = new Options();
    private final Map<String, Integer> held = new HashMap<>();

    public Options() {
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Linked {
    private Linked parent;
    private final Map<String, Integer> held = new HashMap<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Empty {
    private static final Empty EMPTY = new Empty();
    private final Map<String, Integer> held = new HashMap<>();

    private Empty() {
    }

    static Empty create() {
        return new Empty();
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Generic<T> {
    private static final Generic<Object> EMPTY = new Generic<>();
    private final Map<String, Integer> held = new HashMap<>();

    private Generic() {
    }

    static <T> Generic<T> create() {
        return new Generic<>();
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Built {
    public static final Built DEFAULT = builder().build();
    private final Map<String, Integer> held = new HashMap<>();

    private Built(Builder from) {
    }

    static Builder builder() {
        return new Builder();
    }

    static class Builder {
        Built build() {
            return new Built(this);
        }
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Colour {
    static final Colour RED = new Colour();
    static final Colour BLUE = new Colour();
    private final Map<String, Integer> held = new HashMap<>();

    private Colour() {
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Defaults {
    public static final Defaults DEFAULTS = new Defaults();
    private final Map<String, Integer> held = new HashMap<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}
