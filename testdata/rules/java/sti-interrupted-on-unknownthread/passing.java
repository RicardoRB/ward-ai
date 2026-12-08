final class Hashes {
  record Result(boolean interrupted, String text) {}

  boolean stop(Thread worker) {
    return worker.isInterrupted();
  }

  boolean outcome(Result result) {
    return result.interrupted();
  }

  boolean current() {
    return Thread.interrupted();
  }
}
