final class T {
  Res run(Api api) {
    // ok
    try (Res r = api.open()) {
      return null;
    }
  }

  Res other(Api api) {
    return api.open();
  }
}

final class Legacy {
  void declared(Api api) {
    Res r = api.open();
    try {
      r.read();
    } finally {
      r.close();
    }
  }

  void assigned(Api api) {
    Res r;
    r = api.open();
    try {
      r.read();
    } catch (RuntimeException e) {
      throw e;
    } finally {
      r.close();
    }
  }

  interface Opener {
    @com.google.errorprone.annotations.MustBeClosed
    Res open();
  }

  Opener opener(Api api) {
    Opener held = () -> api.open();
    return () -> api.open();
  }
}
