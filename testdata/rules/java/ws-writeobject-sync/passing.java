final class Sample {
  private void writeObject(java.io.ObjectOutputStream out) {
  }
}

final class QuotedJavaWsWriteobjectSync {
  // private synchronized void writeObject(java.io.ObjectOutputStream out) {
  private String quoted = "private synchronized void writeObject(java.io.ObjectOutputStream out) {";
}

final class Guarded implements java.io.Serializable {
  private int value;

  private synchronized void writeObject(java.io.ObjectOutputStream out) throws java.io.IOException {
    out.defaultWriteObject();
  }

  public synchronized void set(int next) {
    value = next;
  }
}

final class Blocked implements java.io.Serializable {
  private int value;

  private synchronized void writeObject(java.io.ObjectOutputStream out) throws java.io.IOException {
    out.defaultWriteObject();
  }

  public void set(int next) {
    synchronized (this) {
      value = next;
    }
  }
}
