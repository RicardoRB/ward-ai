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
