final class Check {
  int next(int count) {
    count = 0;
    return count;
  }
}

final class Inside {
  interface Listener {
    void changed(Object view, int state);
  }

  void create(java.util.List<Listener> listeners) {
    listeners.add(new Listener() {
      public void changed(Object view, int state) {
        view = null;
        state++;
      }
    });
  }
}
