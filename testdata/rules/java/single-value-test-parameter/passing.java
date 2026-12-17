package demo;

final class SampleTest {
  // @TestParameter({"a"}) lists one value
  static final String TEXT = "@TestParameter({\"a\"})";

  @TestParameter({"a", "b"}) String first;

  @TestParameter String second;

  @Other({"a"}) String third;

  void run(@TestParameter boolean enabled, @TestParameter(valuesProvider = Provider.class) String viaProvider) {}

  void other(@Other("a") String value) {}
}
