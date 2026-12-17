class Base {
  void put(int index, String value) {}

  boolean has(String key) {
    return true;
  }

  void swap(int left, int right) {}
}

final class Child extends Base {
  @Override
  void put(int index, String value) {
    super.put(index + 1, value);
  }

  @Override
  boolean has(String key) {
    return super.has(key.isEmpty() ? "none" : key);
  }

  @Override
  void swap(int left, int right) {
    super.swap(right, left);
  }
}
