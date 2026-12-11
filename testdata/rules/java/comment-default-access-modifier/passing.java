class Sample {
  /* default */ int count;

  /* package */ void run() {}

  public Sample() {}

  private int hidden;

  protected void extend() {}

  public static class Inner {
    /* default */ int deep;
  }

  // int lineComment;
  private String text = "int lineComment;";
}

interface Contract {
  void run();
}

enum Mode { ON, OFF }
