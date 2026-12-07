final class Box {
  private String label;

  String show() {
    return label;
  }
}

class Outer {
  String run() {
    Inner inner = new Inner();
    inner.other = "x";
    return inner.show();
  }

  private static class Inner {
    private String stale;
    private String other;

    String show() {
      return stale + other;
    }
  }
}
