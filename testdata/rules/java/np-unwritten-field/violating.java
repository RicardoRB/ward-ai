final class Box {
  private String label;

  int length() {
    return label.length();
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

class WrittenOnlyThroughLocal {
  private Object item;

  void load(Object source) {
    Object item = source;
    item = source;
    item.hashCode();
  }

  String describe() {
    return item.toString();
  }
}
