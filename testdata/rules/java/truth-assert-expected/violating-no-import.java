final class ValueTest {
  void check(int expected) {
    assertThat(expected).isEqualTo(compute());
  }
}
