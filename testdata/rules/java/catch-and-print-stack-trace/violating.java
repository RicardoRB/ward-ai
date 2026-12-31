package demo;

final class Loader {
  void load() {
    try {
      read();
    } catch (Exception e) {
      e.printStackTrace();
    }
  }

  void onlyWhenDebugging(boolean debug) {
    try {
      read();
    } catch (Exception e) {
      if (debug) {
        e.printStackTrace();
      }
    }
  }

  boolean unconditional() {
    try {
      read();
    } catch (Exception e) {
      e.printStackTrace();
      return false;
    }
    return true;
  }

  boolean around(boolean debug) {
    if (debug) {
      try {
        read();
      } catch (Exception e) {
        e.printStackTrace();
        return false;
      }
    }
    return true;
  }

  void twoConditions(boolean debug, boolean trace) {
    try {
      read();
    } catch (Exception e) {
      if (debug) {
        e.printStackTrace();
      }
      if (trace) {
        e.printStackTrace();
      }
    }
  }

  void read() throws Exception {}
}

final class SometimesRethrows {
  void load(boolean strict) {
    try {
      read();
    } catch (Exception e) {
      e.printStackTrace();
      if (!strict) {
        return;
      }
      throw new IllegalStateException(e);
    }
  }

  void read() throws Exception {}
}

class SometimesRethrows {
  void f(boolean quiet) {
    try {
      go();
    } catch (Exception e) { // BAD
      e.printStackTrace();
      if (quiet) {
        return;
      }
      throw new IllegalStateException(e);
    }
  }
}

class Replaced {
  void rethrown() {
    try {
      go();
    } catch (Exception e) {
      e.printStackTrace();
      throw new IllegalStateException("failed");
    }
  }

  void conditional(boolean debug) {
    try {
      go();
    } catch (Exception e) {
      if (debug) {
        e.printStackTrace();
      }
      throw new IllegalStateException(e.getMessage());
    }
  }

  void go() throws Exception {}
}
