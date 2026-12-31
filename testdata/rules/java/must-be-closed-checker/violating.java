final class T {
  void run(Api api) {
    Res r = api.open();
  }
}

final class Leaks {
  void gap(Api api) {
    Res r = api.open();
    r.read();
    try {
      r.read();
    } finally {
      r.close();
    }
  }

  void unclosed(Api api) {
    Res r = api.open();
    try {
      r.close();
    } finally {
      r.read();
    }
  }

  void replaced(Api api, Res other) {
    Res r = api.open();
    try {
      r = other;
    } finally {
      r.close();
    }
  }

  interface Maker {
    Res make();
  }

  Maker maker(Api api) {
    return () -> api.open();
  }
}

final class OwnMarker {
  @interface MustBeClosed {}

  interface Own {
    @MustBeClosed
    Res open();
  }

  Own own(Api api) {
    return () -> api.open(); // hit
  }

  interface Defaulted {
    Res make();

    @com.google.errorprone.annotations.MustBeClosed
    default Res other() {
      return null;
    }
  }

  Defaulted defaulted(Api api) {
    return () -> api.open(); // hit
  }
}
