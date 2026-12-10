final class Box {
  private int size;
  private int doubled;

  Box() {
    size = 1;
    doubled = size * 2;
  }
}

final class Meter {
  private long lastMs;
  private final java.util.function.LongSupplier sinceLast;

  Meter() {
    sinceLast = () -> lastMs == 0L ? -1L : System.currentTimeMillis() - lastMs;
  }

  void mark() {
    lastMs = System.currentTimeMillis();
  }
}

final class Footer {
  private boolean loading;
  private Runnable listener;

  Footer(java.util.List<Runnable> clicks) {
    clicks.add(() -> {
      if (listener != null && !loading) {
        listener.run();
      }
    });
    clicks.add(new Runnable() {
      public void run() {
        loading = !loading;
      }
    });
  }
}
