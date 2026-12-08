final class Sample {
  volatile int count;
  void run() {
    count++;
  }
}

final class Unlocked {
  private volatile int version;

  int increaseVersion() {
    return ++version;
  }
}
