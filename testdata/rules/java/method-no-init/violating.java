import org.jspecify.annotations.NullMarked;

@NullMarked
class Pair {
  private String left;
  private String right;

  Pair(String left) {
    this.left = left;
  }

  Pair() {
  }
}

@NullMarked
class Plain {
  private String id;

  protected Plain() {}
}

@NullMarked
class Borrowed {
  private String name;

  Borrowed(Borrowed other) {
    other.init();
  }

  void init() {
    name = "";
  }
}

@NullMarked
class Overloaded {
  private String name;

  Overloaded() {
    init();
  }

  void init() {}

  void init(String value) {
    name = value;
  }
}

@NullMarked
class Lists {
  private Lists() {}

  private static void load(Mode mode) {
    mode.other = "k";
  }

  enum Mode {
    ON;

    private String keys;
    private String other;

    Mode() {
      load(this);
    }
  }
}

@NullMarked
class Sometimes {
  private String name;

  Sometimes(boolean flag) {
    if (flag) {
      throw new UnsupportedOperationException();
    }
  }

  Sometimes(int flag) {
    if (flag > 0) {
      return;
    }
    throw new UnsupportedOperationException();
  }

  @javax.inject.Inject
  Sometimes(String value) {
    name = value;
  }
}

@interface Autowired {}

@interface Inject {}

@NullMarked
class OwnMarkers {
  private String sink;

  OwnMarkers() { // hit
  }

  @Autowired
  void setSink(String value) {
    sink = value;
  }

  @Inject
  void other(String value) {
    sink = value;
  }
}

@NullMarked
class Sometimes {
  private String sink;

  Sometimes(boolean fail) { // hit
    if (fail) {
      throw new IllegalStateException();
    }
  }
}

@NullMarked
class SetInOneBranch {
  private String name;

  SetInOneBranch() {
  }

  @org.springframework.beans.factory.annotation.Autowired
  void wire(java.util.Map<String, String> values) {
    if (values.containsKey("name")) {
      name = values.get("name");
    }
  }
}
