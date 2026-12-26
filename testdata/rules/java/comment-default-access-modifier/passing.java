class Sample {
  /* default */ int count;

  /* package */ void run() {}

  public Sample() {}

  private int hidden;

  protected void extend() {}

  public static class Inner {
    /* default */ int deep;
  }

  @Test
  void checksTheCount() {}

  @org.junit.jupiter.api.BeforeEach
  void setUp() {}

  @VisibleForTesting
  int probe;

  // int lineComment;
  private String text = "int lineComment;";

  /* default */ interface Contract {
    void run();
    void walk();
  }

  /* default */ enum Mode { ON, OFF }
}
