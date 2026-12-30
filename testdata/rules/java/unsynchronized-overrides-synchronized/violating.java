class Counter {
  synchronized void add(int amount) {}

  synchronized int total() {
    return 0;
  }
}

class FastCounter extends Counter {
  @Override
  void add(int amount) {}
}

class Partly extends Counter {
  @Override
  void add(int amount) {
    amount++;
    super.add(amount);
  }
}
