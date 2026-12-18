class Base {
  void move(int from, int to) {}
}

class Derived extends Base {
  @Override
  void move(int to, int from) {}
}
