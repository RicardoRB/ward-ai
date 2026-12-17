class Base {
  void put(int index, String value) {}
}

final class Child extends Base {
  void put(int index, String value) {
    super.put(index, value);
  }
}
