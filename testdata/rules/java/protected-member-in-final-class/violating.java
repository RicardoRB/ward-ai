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

class Packaged {
  void refresh() {}
}

final class Raised extends Packaged {
  @Override
  protected void refresh() {}
}

final class Unrelated {
  static class Parent {
    protected void paint() {}
  }
}

class Painter {
  static class Parent {}

  static final class Child extends Parent {
    protected void paint() {}
  }
}
