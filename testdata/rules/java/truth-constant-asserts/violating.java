import static com.google.common.truth.Truth.assertThat;

final class ValueTest {
  void checks(String name) {
    assertThat(1).isEqualTo(name.length());
    assertThat("fixed").isEqualTo(name);
    assertThat(-2).isLessThan(name.length());
  }
}
