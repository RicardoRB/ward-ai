import javax.annotation.concurrent.GuardedBy;

class Passing {
  @GuardedBy("LOCK")
  static int count;

  @GuardedBy("Passing.class")
  static void bump() {}

  @GuardedBy("this")
  int instanceCount;

  static final Object LOCK = new Object();

  // @GuardedBy("this") static int hidden;
  static final String NOTE = "@GuardedBy(\"this\") static int hidden;";
}
