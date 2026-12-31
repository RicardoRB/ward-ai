// passes
final class Check {
  @FunctionalInterface
  interface Handler {
    void handle();
  }

  @FunctionalInterface
  interface Task extends Handler {
    void run();

    @Override
    default void handle() { run(); }
  }

  interface Plain extends Handler {
    void run();

    @Override
    default void handle() { run(); run(); }
  }
}

final class Widened {
  @FunctionalInterface
  interface Source {
    CharSequence read();
  }

  @FunctionalInterface
  interface Text extends Source {
    String text();

    @Override
    default CharSequence read() { return (CharSequence) text(); }
  }

  @FunctionalInterface
  interface Raw extends Source {
    String text();

    @Override
    default CharSequence read() { return (String) text(); }
  }
}
