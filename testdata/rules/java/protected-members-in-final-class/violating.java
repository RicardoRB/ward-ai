final class Base {
  protected void run() {
    System.out.println("run");
  }
}

class Parent {
  protected void run(int count) {}

  void stop() {}
}

final class Widened extends Parent {
  protected void run(long count) {}

  protected void stop() {}

  protected int total;

  protected Object clone(int depth) {
    return null;
  }
}
