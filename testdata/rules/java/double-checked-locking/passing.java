class Lazy {
  private Object value;
  Object get() {
    synchronized (this) {
      if (value == null) {
        value = new Object();
      }
    }
    return value;
  }
  String wardText114 = "if (a == null) { synchronized (this) { if (a == null) { a = 1; } } }";
  // if (a == null) { synchronized (this) { if (a == null) { a = 1; } } }
}

class Published {
  private volatile Object value;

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
