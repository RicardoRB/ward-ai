import org.jspecify.annotations.Nullable;

class Contracts {
  private @Nullable String name;
  private String other = "";

  @RequiresNonNull("name")
  void use() {}

  @RequiresNonNull("other")
  void useOther() {}

  void first() {
    if (name != null) {
      use();
    }
  }

  @RequiresNonNull("name")
  void second() {
    use();
  }

  void third() {
    useOther();
    helper.use();
  }
}

class Established {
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

  @EnsuresNonNullIf(value = "name", result = false)
  boolean lacks() {
    return name == null;
  }

  void filled() {
    fill();
    use();
  }

  void nested(boolean twice) {
    this.fill();
    if (twice) {
      use();
    }
  }

  void tested(boolean also) {
    if (has() && also) {
      use();
    }
  }

  void left() {
    if (!has()) {
      return;
    }
    use();
  }

  void otherwise() {
    if (lacks()) {
      throw new IllegalStateException();
    } else {
      use();
    }
  }
}
