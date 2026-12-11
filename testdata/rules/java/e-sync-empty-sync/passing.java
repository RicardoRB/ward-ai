final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    synchronized (lock) {
      list.clear();
    }
  }
  String wardText119 = "synchronized (this) {}";
  // synchronized (this) {}
}
