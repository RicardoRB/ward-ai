final class T {
  @Provides
  @Nullable
  Object get() {
    return null;
  }

  Object other() {
    return null;
  }
}

final class TypeUse {
  @Provides
  byte @Nullable [] bytes() {
    return null;
  }

  @Provides
  java.lang.@Nullable Object qualified() {
    return null;
  }

  @Provides
  TypeUse.@Nullable Inner nested() {
    return null;
  }

  static final class Inner {}
}
