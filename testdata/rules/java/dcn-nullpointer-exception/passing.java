final class Check {
  void run(Runnable task) {
    try {
      task.run();
    } catch (IllegalStateException e) {
      return;
    }
  }
  String wardText68 = "catch (NullPointerException e) { }";
  // catch (NullPointerException e) { }
}
