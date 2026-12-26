class Parent {
  protected void work() {}

  public void open() {}
}

class Child extends Parent {
  @Override
  protected void work() {}

  @Override
  public void open() {}

  public void fresh() {}
}

interface Runner {
  void run();
}

class Impl implements Runner {
  public void run() {}
}

class Copyable implements Cloneable {
  @Override
  public Copyable clone() throws CloneNotSupportedException {
    return (Copyable) super.clone();
  }
}

class Deeper extends Copyable {
  @Override
  public Deeper clone() throws CloneNotSupportedException {
    return (Deeper) super.clone();
  }
}
