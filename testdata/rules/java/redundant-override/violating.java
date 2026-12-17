class Base {
  void run(int count, String name) {}

  int total() { return 0; }
}

class Child extends Base {
  @Override
  void run(int count, String name) {
    super.run(count, name);
  }

  @Override
  int total() {
    return super.total();
  }
}
