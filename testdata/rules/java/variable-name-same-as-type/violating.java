package demo;

final class Counter {
  Counter Counter = null;

  void use(Counter Counter) {}

  void local() {
    Counter Counter = new Counter();
  }
}
