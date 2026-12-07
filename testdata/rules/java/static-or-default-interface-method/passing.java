interface Passing {
  void first();

  int LIMIT = 1;

  interface Inner {}
}

interface NoAndroidInSight {
  default void first() {}

  static void second() {}
}
