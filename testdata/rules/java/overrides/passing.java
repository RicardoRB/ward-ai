class Base {
  void many(int... values) {}

  void few(int[] values) {}
}

final class Child extends Base {
  @Override void many(int... values) {}

  @Override void few(int[] values) {}

  void unrelated(int[] values) {}
}
