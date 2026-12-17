import javax.annotation.concurrent.GuardedBy;

class Violating {
  @GuardedBy("this")
  static int count;

  @GuardedBy("this")
  static void bump() {}

  @GuardedBy("this")
  int fine;
}
