// passes
final class Check {
  Runnable make() {
    return new Runnable() {
      public void run() { helper(); }
      void helper() {}
    };
  }
  Object plain() {
    return new Object() {
      void extra() {}
    };
  }
  Runnable priv() {
    return new Runnable() {
      public void run() {}
      private void hidden() {}
    };
  }
  Handler handler() {
    return new Handler() {
      @Override
      public void handle() {}
      @Override
      public void close() {}
    };
  }
}

interface Handler extends AutoCloseable {
  void handle();
}
