final class Checks {
  Listener handler;

  void enter(Object candidate) {
    if (candidate instanceof Listener) ((Listener) candidate).enter(this);
    if (handler != null) handler.enter(this);
    if (handler != null) {
      handler.enter(this);
    }
    if (handler != null) call(handler, () -> {});
    if (matches((candidate != null) && (matches(((candidate)))))) start();
  }

  void call(Listener listener, Runnable action) {
    action.run();
  }

  boolean matches(Object value) {
    return value != null;
  }

  void start() {
  }

  interface Listener {
    void enter(Object source);
  }
}
