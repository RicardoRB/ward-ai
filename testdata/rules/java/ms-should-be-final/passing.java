class ConstantsOk {
  public static final int MAX_SIZE = 10;
  public static int counter = 0;
}

final class QuotedJavaMsShouldBeFinal {
  // public static int MAX_SIZE = 10;
  private String quoted = "public static int MAX_SIZE = 10;";
}
