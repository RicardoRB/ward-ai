import static com.google.common.truth.Truth.assertThat;

final class MapTest {
  void check(java.util.Map<String, String> map) {
    assertThat(map.get("k")).isEqualTo("v");
    assertThat(map).containsEntry("k", "v");
    String fallback = map.getOrDefault("k", "v");
    String text = "assertThat(map.getOrDefault(k, v))";
    // assertThat(map.getOrDefault("k", "v")).isEqualTo("v");
  }
}
