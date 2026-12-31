interface Api {
  /** Runs it. */
  void run();
}
class Impl implements Runnable {
  /** Runs it. {@inheritDoc} */
  @Override public void run() {}
}

class Helper {
  /** Runs it. {@inheritDoc} */
  private void help() {}

  /** Runs it. {@inheritDoc} */
  static void start() {}
}

interface Tools {
  /** Runs it. {@inheritDoc} */
  private void help() {}

  /** Runs it. {@inheritDoc} */
  static void start() {}
}
