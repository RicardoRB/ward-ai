final class Check {
  int next(int count) {
    count = count + 1;
    return count;
  }
}

final class Anonymous {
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
}
