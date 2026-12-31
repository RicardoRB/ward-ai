class Contracts {
  private String name;
  private String size;

  @EnsuresNonNull("name")
  void init() {
    size = "";
  }

  @EnsuresNonNull({"name", "size"})
  void both() {
    this.name = "";
  }
}

class Exits {
  private String name;

  @EnsuresNonNull("name")
  void sometimes(boolean bad) {
    if (bad) {
      throw new IllegalStateException();
    }
  }

  @EnsuresNonNull("name")
  void late(boolean skip) {
    if (skip) {
      return;
    }
    java.util.Objects.requireNonNull(name);
  }

  @EnsuresNonNull("name")
  void swallows() {
    if (name == null) {
      log();
    }
  }

  void log() {}
}

class Lookalike {
  private String name;

  @EnsuresNonNull("name")
  void own() { // hit
    requireNonNull(name);
  }

  private static void requireNonNull(Object value) {}

  static class Objects {
    static void requireNonNull(Object value) {}
  }

  @EnsuresNonNull("name")
  void shadowed() { // hit
    Objects.requireNonNull(name);
  }
}

class HelperOnOnePath {
  private String name;

  @EnsuresNonNull("name")
  void maybe(boolean wanted) {
    if (wanted) {
      fill();
    }
  }

  private void fill() {
    name = "";
  }
}
