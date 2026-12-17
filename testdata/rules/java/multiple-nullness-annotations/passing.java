package demo;

final class Names {
  // @Nullable @NonNull contradict each other
  static final String TEXT = "@Nullable @NonNull";

  @Nullable @Deprecated String first;

  @NonNull String second() {
    return "";
  }
}
