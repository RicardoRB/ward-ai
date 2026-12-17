final class Gate {
  private boolean done;
  private static String cache;

  void once() {
    if (done) return;
    done = true;
  }

  static String shared(String key) {
    String hit = cache;
    synchronized (Gate.class) {
      cache = key;
    }
    return hit;
  }
}
