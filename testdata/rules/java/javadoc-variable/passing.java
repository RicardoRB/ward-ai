class P {
  /** Documented. */
  public int a;
  // Also a comment before it.
  public int b;
  private int hidden;
  int packaged;
}

class LocalMembers {
  void run() {
    class Inner {
      public int innerPublic;
    }
    Object o =
        new Object() {
          public int anonymousPublic;
        };
  }
}
