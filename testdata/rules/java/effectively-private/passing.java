class Outer {
  public static class Open {
    public int count;

    public Open() {}
  }

  private static class Inner {
    int count;
    private String name;

    Inner() {}

    @Override
    public String toString() {
      return name;
    }

    @Deprecated
    public int old;
  }
}
