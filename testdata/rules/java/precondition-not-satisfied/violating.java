import org.jspecify.annotations.Nullable;

class Contracts {
  private @Nullable String name;

  @RequiresNonNull("name")
  void use() {}

  void first() {
    use();
  }

  void second() {
    this.use();
  }
}

class Missed {
  private @Nullable String name;

  @RequiresNonNull("name")
  void use() {}

  @EnsuresNonNull("name")
  void fill() {
    name = "";
  }

  @EnsuresNonNullIf("name")
  boolean has() {
    return name != null;
  }

  void sometimes(boolean yes) {
    if (yes) {
      fill();
    }
    use();
  }

  void after() {
    use();
    fill();
  }

  void reversed() {
    if (!has()) {
      use();
    }
  }

  void either(boolean also) {
    if (has() || also) {
      use();
    }
  }
}
