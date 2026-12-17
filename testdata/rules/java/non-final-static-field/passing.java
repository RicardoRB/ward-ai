class Registry {
  static final int LIMIT = 3;
  private static final String NAME = "x";
  static volatile boolean ready;
  @Inject static Service service;
  int plain;
  private final java.util.List<String> items = new java.util.ArrayList<>();
  // static int hidden;
  String text = "static int hidden;";
}

interface Constants {
  int VALUE = 1;
}
