final class Sample {
  private synchronized void writeObject(java.io.ObjectOutputStream out) {
  }
}

final class Alone implements java.io.Serializable {
  private static int count;
  private final Object lock = new Object();

  private synchronized void writeObject(java.io.ObjectOutputStream out) throws java.io.IOException {
    out.defaultWriteObject();
  }

  static synchronized void count() {
    count++;
  }

  void other() {
    synchronized (lock) {
      new Object() {
        void run() {
          synchronized (this) {
          }
        }
      };
    }
  }
}
