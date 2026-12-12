abstract class Builder {
  abstract Builder self();

  Builder next() {
    return new Builder() {
      Builder self() {
        return this;
      }
    };
  }

  static Builder getThis() {
    return null;
  }

  Object getThis(int mode) {
    return null;
  }

  // Builder self() { return other; } is only a comment
  String text = "Builder self() { return other; }";
}

final class Direct extends Builder {
  @Override
  Builder self() {
    return this;
  }
}
