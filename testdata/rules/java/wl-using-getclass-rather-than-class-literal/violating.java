class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    synchronized (getClass()) {
      list.clear();
    }
  }
}

final class Holder {
  static class Open {
    void run(java.util.List<String> list) {
      synchronized (this.getClass()) {
        list.clear();
      }
    }
  }
}

enum Bodied {
  ONE {};

  void run(java.util.List<String> list) {
    synchronized (getClass()) {
      list.clear();
    }
  }
}
