class Contracts {
  private String name;

  @EnsuresNonNull("name")
  void init() {
    this.name = "";
  }

  @EnsuresNonNull("name")
  abstract void declared();
}

class Exits {
  private String name;

  @EnsuresNonNull("name")
  void never() {
    throw new IllegalStateException();
  }

  @EnsuresNonNull("name")
  void rejects() {
    if (name == null) {
      throw new IllegalStateException();
    }
  }

  @EnsuresNonNull("name")
  void demands() {
    java.util.Objects.requireNonNull(this.name);
  }

  @EnsuresNonNull("name")
  void delegates() {
    init();
  }

  @EnsuresNonNull("name")
  void helped() {
    fill();
  }

  @EnsuresNonNull("name")
  abstract void init();

  private void fill() {
    name = "";
  }
}
