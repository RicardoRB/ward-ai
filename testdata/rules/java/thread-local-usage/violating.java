import java.util.ArrayList;
import java.util.List;

class Sample {
  private final ThreadLocal<String> perInstance = new ThreadLocal<>();

  void run() {
    ThreadLocal<Integer> local = new ThreadLocal<>();
    local.set(1);
  }
}

class Clock<T> {
  private static final int WIDTH = 8;
  private final T owner = null;
  private final ThreadLocal<Long> started = new ThreadLocal<>();
  private final ThreadLocal<List<String>> names = ThreadLocal.withInitial(ArrayList::new);
  private final ThreadLocal<byte[]> buffer = ThreadLocal.withInitial(() -> new byte[WIDTH]);
  private final ThreadLocal<String> label = ThreadLocal.withInitial(Clock::fallback);
  private final ThreadLocal<String> anonymous = new ThreadLocal<String>() {
    @Override
    protected String initialValue() {
      return this.getClass().getName() + seed();
    }

    private String seed() {
      return "";
    }
  };
  private final ThreadLocal<String> later;

  Clock(String prefix) {
    later = ThreadLocal.withInitial(() -> "fixed");
  }

  private static String fallback() {
    return "";
  }
}

class Timing {
  private final ThreadLocal<Long> began = new ThreadLocal<>();
  private final ThreadLocal<List<String>> rows = new ThreadLocal<>();

  void start() {
    began.set(System.currentTimeMillis());
    rows.set(new ArrayList<>());
    rows.get().size();
  }
}

class Scratch {
    private final ThreadLocal<java.util.List<String>> lines = ThreadLocal.withInitial(java.util.ArrayList::new);

    void gather(String line) {
        java.util.List<String> list = lines.get();
        list.clear();
        list.add(line);
    }
}
