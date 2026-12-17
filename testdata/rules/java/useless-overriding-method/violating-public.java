class Base {
  protected void close() {}
}

final class Child extends Base {
  @Override
  public void close() {
    super.close();
  }
}
