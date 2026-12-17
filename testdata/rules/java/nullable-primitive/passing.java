package demo;

final class Values {
  // @Nullable int is meaningless
  static final String TEXT = "@Nullable int";

  @Nullable Integer count;

  void take(@Nullable String value) {}

  @Nullable int[] get() {
    return null;
  }
}
