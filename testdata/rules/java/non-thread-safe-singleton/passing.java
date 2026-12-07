class Singleton {
  private static final Singleton INSTANCE = new Singleton();
  static Singleton get() {
    if (INSTANCE == null) {
      return null;
    }
    return INSTANCE;
  }
}

class Defaulted {
  private final Object context;

  Defaulted(Object context) {
    if (context == null) {
      context = new Object();
    }
    this.context = context;
  }
}

class PerRequest {
  private Object cached;
  private final Object source = new Object();

  Object cached() {
    if (cached == null) {
      cached = new Object();
    }
    return cached;
  }

  void reset() {
    if (this.cached == null) {
      this.cached = new StringBuilder();
    }
  }
}
