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

class Outer {
  private volatile Object instance;

  static class Inner {
    private static Object instance;

    static Object get() {
      if (instance == null) { // hit
        synchronized (Inner.class) {
          if (instance == null) {
            instance = new Object();
          }
        }
      }
      return instance;
    }
  }
}

class FilledLate {
  private volatile java.util.List<String> first;

  java.util.List<String> get() {
    if (first == null) { // hit
      synchronized (this) {
        if (first == null) {
          first = new java.util.ArrayList<>();
          first.add("x");
        }
      }
    }
    return first;
  }
}
