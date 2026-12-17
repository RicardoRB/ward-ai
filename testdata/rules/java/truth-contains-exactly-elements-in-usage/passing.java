import static com.google.common.truth.Truth.assertThat;

final class ListTest {
  void check(java.util.List<Integer> actual, java.util.List<Integer> expected) {
    assertThat(actual).containsExactlyElementsIn(expected);
    assertThat(actual).containsExactlyElementsIn(load());
    assertThat(actual).containsExactly(1, 2);
    String text = "containsExactlyElementsIn(ImmutableList.of(1, 2))";
    // assertThat(actual).containsExactlyElementsIn(ImmutableList.of(1, 2));
  }
}
