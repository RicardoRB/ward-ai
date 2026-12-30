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

class FilledFirst {
  private volatile java.util.List<String> first;

  java.util.List<String> get() {
    if (first == null) {
      synchronized (this) {
        if (first == null) {
          java.util.List<String> made = new java.util.ArrayList<>();
          made.add("x");
          first = made;
        }
      }
    }
    return first;
  }
}
