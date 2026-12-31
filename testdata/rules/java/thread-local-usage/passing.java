import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.Map;
import java.util.function.Supplier;

class Sample {
  private static final ThreadLocal<String> SHARED = new ThreadLocal<>();
  static final java.lang.ThreadLocal<Integer> OTHER = new java.lang.ThreadLocal<>();

  void run() {
    String value = SHARED.get();
    // ThreadLocal<String> hidden = null;
    String text = "ThreadLocal<String> hidden = null;";
  }
}

class Pool<T> {
  final ThreadLocal<ArrayDeque<T>> idle;
  private final ThreadLocal<T> last = new ThreadLocal<>();

  Pool() {
    this.idle = ThreadLocal.withInitial(ArrayDeque::new);
  }

  class Lease {
    private final ThreadLocal<T> held = new ThreadLocal<>();
  }
}

class Buffers {
  private final int size;
  private final ThreadLocal<byte[]> direct = ThreadLocal.withInitial(() -> new byte[this.size]);
  private final ThreadLocal<byte[]> bare = ThreadLocal.withInitial(() -> new byte[size]);
  private final ThreadLocal<byte[]> called = ThreadLocal.withInitial(this::allocate);
  private final ThreadLocal<byte[]> helped = ThreadLocal.withInitial(() -> allocate());
  private final ThreadLocal<byte[]> anonymous = new ThreadLocal<byte[]>() {
    @Override
    protected byte[] initialValue() {
      return new byte[size];
    }
  };

  Buffers(int size) {
    this.size = size;
  }

  private byte[] allocate() {
    return new byte[size];
  }
}

class Factories {
  private final ThreadLocal<String> names;
  private ThreadLocal<String> doubled;
  private final ThreadLocal<String> given;

  Factories(Supplier<String> factory, int width, ThreadLocal<String> injected) {
    names = ThreadLocal.withInitial(factory);
    int padded = width * 2;
    this.doubled = ThreadLocal.withInitial(() -> " ".repeat(padded));
    this.given = injected;
  }
}

class Memo {
  private final ThreadLocal<Map<String, Boolean>> seen = ThreadLocal.withInitial(HashMap::new);
  private final ThreadLocal<Deque<String>> stack = ThreadLocal.withInitial(ArrayDeque::new);
  private final ThreadLocal<String> prefix = new ThreadLocal<>();
  private final String name = "memo";

  boolean matches(String key) {
    Map<String, Boolean> memo = seen.get();
    return memo.computeIfAbsent(key, k -> k.startsWith(name));
  }

  void enter(String frame) {
    stack.get().push(frame);
    this.prefix.set(name + frame);
  }
}
