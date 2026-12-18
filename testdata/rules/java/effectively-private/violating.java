class Outer {
  private static class Inner {
    public int count;
    protected String name;

    public Inner() {}
  }

  private enum Mode {
    FAST;

    public static final int LIMIT = 3;
  }
}
