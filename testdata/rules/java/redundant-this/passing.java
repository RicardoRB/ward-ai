package demo;

final class Counter {
  private int count;
  // this.count is spelled in full only to tell it from a parameter
  private final String note = "this.count";
  private int x;
  private int y;
  private int z;

  Counter(int count) {
    this.count = count;
  }

  Counter(int x, int y) {
    this.x = x;
    this.y = y;
    this.z = 3;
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

  void log() {
    this.show();
  }

  void show() {}
}
