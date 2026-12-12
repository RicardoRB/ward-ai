import static com.google.common.truth.Truth.assertThat;

final class ValueTest {
  void check(int expected, int expectedly, int expected2) {
    assertThat(compute()).isEqualTo(expected);
    assertThat(expected).isEqualTo(expected2);
    assertThat(expectedly).isEqualTo(compute());
    String text = "assertThat(expected).isEqualTo(compute())";
    // assertThat(expected).isEqualTo(compute());
  }
}
