package demo;

final class Counter {
  private int count;
  private int age;

  void bump() {
    this.count += 1;
  }

  int read() {
    return this.count;
  }

  public void setAge(int value) {
    this.age = value;
  }
}
