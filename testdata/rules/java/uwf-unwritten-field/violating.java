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

class OwnLocal {
  private Object item;

  void load(java.util.List<Runnable> actions, Object source) {
    actions.add(() -> {
      Object item = source;
      item = source;
    });
  }

  String describe() {
    return item.toString();
  }
}
