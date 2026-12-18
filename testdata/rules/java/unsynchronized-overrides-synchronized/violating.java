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
