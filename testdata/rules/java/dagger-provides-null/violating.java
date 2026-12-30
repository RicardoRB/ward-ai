final class T {
  @Provides
  Object get() {
    return null;
  }
}

final class NullableElements {
  @Provides
  java.lang.@Nullable Object[] array() {
    return null;
  }

  @Provides
  List<@Nullable String> list() {
    return null;
  }
}
