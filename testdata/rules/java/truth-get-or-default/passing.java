import static com.google.common.truth.Truth.assertThat;

class T {
    void f(java.util.Map<String, Integer> map) {
        assertThat(map.getOrDefault("a", 0)).isEqualTo(1);
        assertThat(map.get("a")).isEqualTo(0);
        // assertThat(map.getOrDefault("a", 0)).isEqualTo(0);
        String s = "assertThat(map.getOrDefault(a, 0)).isEqualTo(0)";
        assertThat(map).containsEntry("a", 0);
    }
}
