package demo;

final class SampleTest {
  @TestParameter({"a"}) String first;

  void run(@TestParameter({"only"}) String second) {}
}
