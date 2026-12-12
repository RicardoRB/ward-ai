final class ListTest {
  void check(java.util.List<Integer> actual) {
    assertThat(actual).containsExactlyElementsIn(ImmutableList.of(1, 2));
  }
}
