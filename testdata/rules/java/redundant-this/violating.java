package demo;

final class Counter {
  private int count;

  void bump() {
    this.count += 1;
  }

  int read() {
    return this.count;
  }

  void log() {
    this.bump();
  }
}
