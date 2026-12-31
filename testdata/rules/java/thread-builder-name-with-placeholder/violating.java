final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Thread.ofVirtual().name("worker-%d");
  }
}

class Padded {
  void f() {
    Thread.ofVirtual().name("worker-%03d");
  }
}
