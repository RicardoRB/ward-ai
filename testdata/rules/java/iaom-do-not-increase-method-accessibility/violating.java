class Parent {
  protected void work() {}

  void hidden() {}

  protected Object copy() {
    return null;
  }
}

class Child extends Parent {
  @Override
  public void work() {}

  @Override
  protected void hidden() {}

  @Override
  public Object copy() {
    return null;
  }
}
