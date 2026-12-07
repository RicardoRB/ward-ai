
final class Sample {
  void run(Object lock) {
    synchronized (lock) {
      work();
    }
  }

  void work() {}
}

final class Guard {
  private final String[] lock = new String[0];
  void run() {
    synchronized (lock) {
      work();
    }
  }

  void work() {}
}
