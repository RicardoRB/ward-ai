import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReadWriteLock;
import java.util.concurrent.locks.ReentrantLock;
import java.util.concurrent.locks.ReentrantReadWriteLock;
import java.util.concurrent.locks.StampedLock;

@Component class Written {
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

@Component class ThroughViews {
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

@Component class Referenced {
  private final Map<String, String> entries = new HashMap<>();

  void copy(Map<String, String> source) {
    source.forEach(entries::put);
  }
}

@Component class Subscribed {
  private final Map<String, String> entries = new HashMap<>();

  Subscribed(EventBus bus) {
    bus.subscribe(this::remember);
  }

  private void remember(String name) {
    entries.put(name, name);
  }
}

@Component class Callbacks {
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

@Component class HandedOver {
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

class UnlockedRead {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    return entries.size();
  }
}

class AfterTheTry {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
    entries.remove("old");
  }
}

class AfterTheUnlockInFinally {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
      entries.remove("old");
    }
  }
}

class UnlockedEarly {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int drop(boolean done) {
    lock.lock();
    try {
      if (done) {
        lock.unlock();
      }
      return entries.size();
    } finally {
      lock.unlock();
    }
  }
}

class UnlockedBeforeTheTry {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    lock.lock();
    lock.unlock();
    try {
      return entries.size();
    } finally {
      lock.unlock();
    }
  }
}

class NoFinallyUnlock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    lock.lock();
    int size = entries.size();
    lock.unlock();
    return size;
  }
}

class AnotherUnlocked {
  private final Lock lock = new ReentrantLock();
  private final Lock other = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    lock.lock();
    try {
      return entries.size();
    } finally {
      other.unlock();
    }
  }
}

class TryInAnInnerBlock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size(boolean open) {
    lock.lock();
    if (open) {
      try {
        return entries.size();
      } finally {
        lock.unlock();
      }
    }
    return 0;
  }
}

class LockedAfterTheAccess {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    try {
      int size = entries.size();
      lock.lock();
      return size;
    } finally {
      lock.unlock();
    }
  }
}

class CaughtOutsideTheLock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  void reset() {
    try {
      lock.lock();
    } catch (RuntimeException e) {
      entries.clear();
    } finally {
      lock.unlock();
    }
  }
}

class OnlyWriteLocked {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int get(String key) {
    return entries.get(key);
  }
}

class TwoFieldLocks {
  private final Lock lock = new ReentrantLock();
  private final Lock other = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    other.lock();
    try {
      return entries.size();
    } finally {
      other.unlock();
    }
  }
}

class LocalLock {
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    Lock local = new ReentrantLock();
    local.lock();
    try {
      entries.put(key, 1);
    } finally {
      local.unlock();
    }
  }
}

class LocalAliasOfTheLock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    Lock local = lock;
    local.lock();
    try {
      return entries.size();
    } finally {
      local.unlock();
    }
  }
}

class ParameterLock {
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key, Lock given) {
    given.lock();
    try {
      entries.put(key, 1);
    } finally {
      given.unlock();
    }
  }
}

@Component class LockFromACall {
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    guard().lock();
    try {
      entries.put(key, 1);
    } finally {
      guard().unlock();
    }
  }
}

class KeptForLater {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key, java.util.concurrent.Executor executor) {
    lock.lock();
    try {
      executor.execute(() -> entries.put(key, 1));
    } finally {
      lock.unlock();
    }
  }
}

class InstanceLockOfAStaticMap {
  private final Lock lock = new ReentrantLock();
  private static final Map<String, Integer> ENTRIES = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      ENTRIES.put(key, 1);
    } finally {
      lock.unlock();
    }
  }
}

class MonitorAndLock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    lock.lock();
    try {
      entries.put(key, 1);
    } finally {
      lock.unlock();
    }
  }

  int size() {
    synchronized (lock) {
      return entries.size();
    }
  }
}

class NegatedTryLock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    if (!lock.tryLock()) {
      try {
        entries.put(key, 1);
      } finally {
        lock.unlock();
      }
    }
  }
}

class CombinedTryLock {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key, boolean force) {
    if (lock.tryLock() || force) {
      try {
        entries.put(key, 1);
      } finally {
        lock.unlock();
      }
    }
  }
}

class TryLockElse {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    if (lock.tryLock()) {
      lock.unlock();
    } else {
      try {
        entries.put(key, 1);
      } finally {
        lock.unlock();
      }
    }
  }
}

class TryLockWithoutFinally {
  private final Lock lock = new ReentrantLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    if (lock.tryLock()) {
      entries.put(key, 1);
      lock.unlock();
    }
  }
}

class WriteUnderTheReadLock {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    rw.readLock().lock();
    try {
      entries.put(key, 1);
    } finally {
      rw.readLock().unlock();
    }
  }
}

class WriteUnderAnAliasedReadLock {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final Lock read = rw.readLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    read.lock();
    try {
      entries.put(key, 1);
    } finally {
      read.unlock();
    }
  }
}

class OtherSideUnlocked {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    rw.writeLock().lock();
    try {
      entries.put(key, 1);
    } finally {
      rw.readLock().unlock();
    }
  }
}

class TwoReadWriteLocks {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final ReadWriteLock second = new ReentrantReadWriteLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    rw.writeLock().lock();
    try {
      entries.put(key, 1);
    } finally {
      rw.writeLock().unlock();
    }
  }

  int size() {
    second.readLock().lock();
    try {
      return entries.size();
    } finally {
      second.readLock().unlock();
    }
  }
}

class AliasThatIsNotFinal {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private Lock write = rw.writeLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    write.lock();
    try {
      entries.put(key, 1);
    } finally {
      write.unlock();
    }
  }
}

class Stamped {
  private final StampedLock stamped = new StampedLock();
  private final Map<String, Integer> entries = new HashMap<>();

  void add(String key) {
    stamped.asWriteLock().lock();
    try {
      entries.put(key, 1);
    } finally {
      stamped.asWriteLock().unlock();
    }
  }
}

class LockOfAnotherPackage {
  private final jobs.Lock guard = new jobs.Lock();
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

class OwnLockType {
  private final Own.ReentrantLock guard = new Own.ReentrantLock();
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

class ReadSideGivenInTheConstructor {
  private final ReadWriteLock rw = new ReentrantReadWriteLock();
  private final Lock read;
  private final Map<String, Integer> entries = new HashMap<>();

  ReadSideGivenInTheConstructor() {
    this.read = rw.readLock();
  }

  void add(String key) {
    read.lock();
    try {
      entries.put(key, 1);
    } finally {
      read.unlock();
    }
  }
}

class CheckedArgument {
  private final Map<String, Long> seen = new HashMap<>();

  synchronized void add(String key) {
    if (key == null) {
      throw new IllegalArgumentException("key");
    }
    seen.put(key, 1L);
  }

  Long get(String key) {
    return seen.get(key);
  }
}

class AsyncStarter {
    private final Map<String, String> held = new HashMap<>();

    void start() {
        java.util.concurrent.CompletableFuture.runAsync(() -> held.put("a", "b"));
    }

    String get(String key) {
        return held.get(key);
    }
}

class PoolStarter {
    private final Map<String, String> held = new HashMap<>();

    void start() {
        var pool = java.util.concurrent.Executors.newFixedThreadPool(4);
        pool.submit(() -> held.put("a", "b"));
    }

    String get(String key) {
        return held.get(key);
    }
}

class VirtualStarter {
    private final Map<String, String> held = new HashMap<>();

    void start() {
        Thread.startVirtualThread(() -> held.put("a", "b"));
    }

    String get(String key) {
        return held.get(key);
    }
}

class BuilderStarter {
    private final Map<String, String> held = new HashMap<>();

    void start() {
        Thread.ofVirtual().start(() -> held.put("a", "b"));
    }

    String get(String key) {
        return held.get(key);
    }
}

class Forked {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.ForkJoinPool pool;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Pooled {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.ThreadPoolExecutor pool;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

@RestControllerAdvice
class Advised {
    private final Map<String, String> held = new HashMap<>();

    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Timed {
    private final Map<String, String> held = new HashMap<>();

    @Scheduled(fixedDelay = 1000)
    void tick() { }

    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Deferred {
    private final Map<String, String> held = new HashMap<>();

    @Async
    void later() { }

    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Counted {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.atomic.AtomicInteger other;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Queued {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.LinkedBlockingQueue<String> other;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Latched {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.CountDownLatch other;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Permits {
    private final Map<String, String> held = new HashMap<>();
    private java.util.concurrent.Semaphore other;
    void put(String key) {
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Parallel {
    private final Map<String, Integer> held = new HashMap<>();

    void count(java.util.List<String> keys) {
        keys.parallelStream().forEach(key -> held.put(key, 1));
    }
}

class Outer {
    private java.util.concurrent.ExecutorService pool;

    void start(Inner in) {
        pool.submit(() -> in.put("a"));
    }

    static class Inner {
        private final Map<String, String> held = new HashMap<>();

        void put(String key) {
            held.put(key, key);
        }

        String get(String key) {
            return held.get(key);
        }
    }
}

class Bounded {
    private final Map<String, String> held = new HashMap<>();


    synchronized void put(String key) {
        if (held.size() > 100) {
            throw new IllegalStateException();
        }
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Contained {
    private final Map<String, String> held = new HashMap<>();


    synchronized void put(String key) {
        if (held.containsKey("a")) {
            throw new IllegalStateException();
        }
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class NotRunning {
    private final Map<String, String> held = new HashMap<>();
    private volatile boolean running;

    synchronized void put(String key) {
        if (!running) {
            throw new IllegalStateException();
        }
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Closed {
    private final Map<String, String> held = new HashMap<>();
    private boolean closed;

    synchronized void put(String key) {
        if (closed) {
            throw new IllegalStateException();
        }
        held.put(key, key);
    }

    String get(String key) {
        return held.get(key);
    }
}

class Present {
    private final Map<String, Integer> held = new HashMap<>();

    synchronized void put(String key) {
        Integer old = held.get(key);
        if (old != null) {
            throw new IllegalStateException();
        }
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Beside {
    private final Map<String, Integer> held = new HashMap<>();
    private final Map<String, String> other = new java.util.concurrent.ConcurrentHashMap<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Typed {
    private final Map<String, Integer> held = new HashMap<>();
    private final java.util.concurrent.ConcurrentMap<String, String> other = make();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Keys {
    private final Map<String, Integer> held = new HashMap<>();
    private final java.util.Set<String> other = java.util.concurrent.ConcurrentHashMap.newKeySet();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Queued {
    private final Map<String, Integer> held = new HashMap<>();
    private final java.util.Queue<String> other = new java.util.concurrent.LinkedBlockingQueue<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Copied {
    private final Map<String, Integer> held = new HashMap<>();
    private final java.util.List<String> other = new java.util.concurrent.CopyOnWriteArrayList<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Eager {
    private static final Eager INSTANCE = new Eager();
    private final Map<String, Integer> held = new HashMap<>();

    static Eager getInstance() {
        return INSTANCE;
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Lazy {
    private static Lazy instance;
    private final Map<String, Integer> held = new HashMap<>();

    private Lazy() {
    }

    static Lazy getInstance() {
        if (instance == null) {
            instance = new Lazy();
        }
        return instance;
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

enum Only {
    INSTANCE;

    private final Map<String, Integer> held = new HashMap<>();

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Held {
    private final Map<String, Integer> held = new HashMap<>();

    private static class Holder {
        static final Held INSTANCE = new Held();
    }

    static Held getInstance() {
        return Holder.INSTANCE;
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Checked {
    private static volatile Checked only;
    private final Map<String, Integer> held = new HashMap<>();

    private Checked() {
    }

    static Checked of() {
        if (only == null) {
            synchronized (Checked.class) {
                if (only == null) {
                    only = new Checked();
                }
            }
        }
        return only;
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}

class Quiet {
    private static final Quiet ONE = new Quiet();
    private final Map<String, Integer> held = new HashMap<>();

    private Quiet() {
    }

    static Quiet one() {
        return ONE;
    }

    void put(String key) {
        held.put(key, 1);
    }

    Integer get(String key) {
        return held.get(key);
    }
}
