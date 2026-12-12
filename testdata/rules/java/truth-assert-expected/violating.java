import static com.google.common.truth.Truth.assertThat;

import com.google.common.truth.Truth;

final class ValueTest {
  void check(int expected, int expectedValue) {
    assertThat(expected).isEqualTo(compute());
    assertThat(expectedValue).isEqualTo(compute());
    Truth.assertThat(expected).isEqualTo(compute());
  }
}
