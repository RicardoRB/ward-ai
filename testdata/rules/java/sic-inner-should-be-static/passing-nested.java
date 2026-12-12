final class SuiteTest {
  @Nested
  class Inside {
    int one() {
      return 1;
    }
  }

  @org.junit.jupiter.api.Nested
  class Qualified {}
}
