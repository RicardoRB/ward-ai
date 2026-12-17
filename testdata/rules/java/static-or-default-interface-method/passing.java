interface Passing {
  void first();

  int LIMIT = 1;

  interface Inner {}
}

interface NoAndroidInSight {
  default void first() {}

  static void second() {}
}

final class QuotedJavaStaticOrDefaultInterfaceMethod {
  // default void first() {}
  private String quoted = "default void first() {}";
}
