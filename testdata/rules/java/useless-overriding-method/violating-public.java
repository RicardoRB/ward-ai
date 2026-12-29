class Base {
  public void close() {}

  protected void reset() {}
}

final class Child extends Base {
  @Override
  public void close() {
    super.close();
  }

  @SuppressWarnings("unused")
  @Override
  protected void reset() {
    super.reset();
  }
}

class Grandchild extends Child {}

final class Leaf extends Grandchild {
  public void close() {
    super.close();
  }
}

final class Factory {
  static class Parent {
    public void run() {}
  }

  Object build() {
    return new Parent() {
      @Override
      public void run() {
        super.run();
      }
    };
  }
}
