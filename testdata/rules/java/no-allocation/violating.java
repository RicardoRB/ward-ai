final class T {
  @NoAllocation
  int run() {
    return new Object().hashCode();
  }
}

final class Deferred {
  @NoAllocation
  void fail(Runnable report) {
    Object last = new Object();
    throw wrap(() -> new Object());
  }
}
