class T {
    void f(java.util.Map<String, Integer> map) {
        assertThat(map.getOrDefault("a", 0)).isEqualTo(0);
    }
}
