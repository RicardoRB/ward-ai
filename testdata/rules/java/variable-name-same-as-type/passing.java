package demo;

final class Counter {
  // Counter Counter confuses a variable with its type
  static final String TEXT = "Counter Counter";

  Counter counter = null;

  void use(Counter other) {}

  void local() {
    int count = 0;
  }
}
