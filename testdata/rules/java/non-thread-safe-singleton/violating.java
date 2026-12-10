class Singleton {
  private static Singleton instance;
  static Singleton get() {
    if (instance == null) {
      instance = new Singleton();
    }
    return instance;
  }
}

class Registry {
  private static Registry shared;
  private Object local;

  static Registry shared() {
    if (shared == null) {
      shared = new Registry();
    }
    return shared;
  }

  Object local() {
    if (local == null) {
      local = new Object();
    }
    return local;
  }
}

class InstanceLock {
  private static InstanceLock instance;

  synchronized InstanceLock get() {
    if (instance == null) {
      instance = new InstanceLock();
    }
    return instance;
  }
}
