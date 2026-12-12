import static com.google.common.truth.Truth.assertThat;

final class ListTest {
  void check(java.util.List<Integer> actual) {
    assertThat(actual).containsExactlyElementsIn(ImmutableList.of(1, 2));
    assertThat(actual).containsExactlyElementsIn(Arrays.asList(1, 2));
  }
}
