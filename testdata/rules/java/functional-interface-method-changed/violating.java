final class Check {
  @FunctionalInterface
  interface Handler {
    void handle();
  }

  @FunctionalInterface
  interface Task extends Handler {
    void run();

    @Override
    default void handle() { run(); run(); }
  }
}

final class Narrowed {
  @FunctionalInterface
  interface Source {
    Object read();
  }

  @FunctionalInterface
  interface Text extends Source {
    Object any();

    @Override
    default Object read() { return (String) any(); }
  }
}
