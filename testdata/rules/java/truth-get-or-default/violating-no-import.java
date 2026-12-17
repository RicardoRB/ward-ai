final class MapTest {
  void check(java.util.Map<String, String> map) {
    assertThat(map.getOrDefault("k", "v")).isEqualTo("v");
  }
}
