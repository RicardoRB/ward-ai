final class Box {
  private String label;

  Box(String label) {
    this.label = label;
  }

  int length() {
    return label.length();
  }
}

class LambdaShadow {
  private Object item;

  void load(java.util.function.Supplier<Object> source, java.util.function.Consumer<java.util.function.Consumer<Object>> subscribe) {
    java.util.function.Supplier<Object> producer = () -> {
      Object item = source.get();
      return item;
    };
    subscribe.accept(result -> {
      item = result;
    });
    producer.get();
  }

  String describe() {
    return item.toString();
  }
}

class AnonymousParamShadow {
  interface Listener {
    void changed(Object view, int state);
  }

  private Object view;

  void create(Object created, java.util.List<Listener> listeners) {
    view = created;
    listeners.add(new Listener() {
      public void changed(Object view, int state) {
        view.hashCode();
      }
    });
  }

  int size() {
    return view.hashCode();
  }
}

class SiblingScopes {
  private Runnable task;
  private Object other;
  private Object third;

  void init(java.util.function.Supplier<Object> lookup, boolean flag, java.util.List<Object> items) {
    try {
      task = (Runnable) lookup.get();
    } catch (final ClassCastException wrongType) {
      final Object task = lookup.get();
      throw new IllegalStateException("not a task: " + task);
    }
    if (flag) {
      other = lookup.get();
    } else {
      Object other = lookup.get();
      other.hashCode();
    }
    third = lookup.get();
    for (Object third : items) {
      third.hashCode();
    }
  }

  void run() {
    task.run();
    other.hashCode();
    third.hashCode();
  }
}
