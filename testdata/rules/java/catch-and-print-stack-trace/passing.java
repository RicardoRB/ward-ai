package demo;

final class Loader {
  // e.printStackTrace() writes to the standard error
  static final String TEXT = "e.printStackTrace()";

  void load(Exception e) {
    e.printStackTrace();
  }

  void quiet() {
    try {
      read();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }

  void read() throws Exception {}

  boolean checked(boolean debug) {
    try {
      read();
    } catch (Exception e) {
      if (debug) {
        e.printStackTrace();
      }
      return false;
    }
    return true;
  }

  Exception failure;

  void kept(boolean debug) {
    try {
      read();
    } catch (Exception e) {
      failure = e;
      if (debug) e.printStackTrace();
    }
  }

  void reported(boolean debug) {
    try {
      read();
    } catch (Exception e) {
      report(e);
      if (debug) {
        e.printStackTrace();
      }
    }
  }

  void report(Exception e) {}
}

final class Rethrows {
  void load() {
    try {
      read();
    } catch (Exception e) {
      e.printStackTrace();
      throw new IllegalStateException(e);
    }
  }

  void read() throws Exception {}
}
