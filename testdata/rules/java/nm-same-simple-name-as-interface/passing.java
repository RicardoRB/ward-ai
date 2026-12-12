final class Task implements Runnable {
  public void run() {
  }
}

final class QuotedJavaNmSameSimpleNameAsInterface {
  // final class Task implements java.util.concurrent.Task {
  private String quoted = "final class Task implements java.util.concurrent.Task {";
}
