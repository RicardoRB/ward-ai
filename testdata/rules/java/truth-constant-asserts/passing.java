import static com.google.common.truth.Truth.assertThat;

final class ValueTest {
  void checks(String name) {
    assertThat(name.length()).isEqualTo(1);
    assertThat(name).isEqualTo("fixed");
    assertThat(1);
    other(1).isEqualTo(2);
  }

  Object other(int value) {
    return null;
  }

  // assertThat(1).isEqualTo(2) is only a comment
  String text = "assertThat(1).isEqualTo(2)";
}
