import static com.google.common.truth.Truth.assertThat;

final class MapTest {
  void check(java.util.Map<String, String> map) {
    assertThat(map.getOrDefault("k", "v")).isEqualTo("v");
  }
}
