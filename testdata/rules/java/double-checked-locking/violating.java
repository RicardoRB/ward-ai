class Lazy {
  private Object value;
  Object get() {
    if (value == null) {
      synchronized (this) {
        if (value == null) {
          value = new Object();
        }
      }
    }
    return value;
  }
}

class Other {
  private volatile Object ready;
  private Object value;

  Object get() {
    if (value == null) { // hit
      synchronized (this) {
        if (value == null) {
          value = new Object();
        }
      }
    }
    return value;
  }
}
