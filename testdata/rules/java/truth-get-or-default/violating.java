import static com.google.common.truth.Truth.assertThat;

class T {
    void f(java.util.Map<String, Integer> map) {
        assertThat(map.getOrDefault("a", 0)).isEqualTo(0);
        assertThat(map.getOrDefault(key(), "none")).isEqualTo("none");
    }
}
