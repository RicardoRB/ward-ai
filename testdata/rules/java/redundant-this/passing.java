package demo;

final class Counter {
  private int count;
  // this.count is spelled in full only to tell it from a parameter
  private final String note = "this.count";

  Counter(int count) {
    this.count = count;
  }

  void set(int count) {
    this.count = count;
  }

  int read() {
    return count;
  }

  Counter self() {
    return this;
  }

  int via(Counter other) {
    return other.count;
  }
}
