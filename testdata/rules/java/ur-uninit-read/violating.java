final class Box {
  private int size;
  private int doubled;

  Box() {
    doubled = size * 2;
    size = 1;
  }
}

final class Counter {
  private int count;
  private int size;

  Counter() {
    this.size = this.count + 1;
  }
}
