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
