package demo;

final class Jobs {
  // @Nullable void returns nothing
  static final String TEXT = "@Nullable void";

  @Nullable String name() {
    return null;
  }

  @Override
  void run() {}
}
