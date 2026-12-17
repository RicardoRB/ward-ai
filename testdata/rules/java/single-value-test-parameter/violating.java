package demo;

final class SampleTest {
  @TestParameter({"a"}) String first;

  void run(@TestParameter({"only"}) String second) {}

  void single(@TestParameter("RED") String color, @TestParameter(value = "x") String other) {}
}
