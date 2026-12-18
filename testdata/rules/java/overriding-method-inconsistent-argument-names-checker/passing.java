class Base {
  void move(int from, int to) {}

  void scale(int factor, int offset) {}
}

class Derived extends Base {
  @Override
  void move(int from, int to) {}

  @Override
  void scale(int ratio, int shift) {}

  void move(long to, long from) {}
}
