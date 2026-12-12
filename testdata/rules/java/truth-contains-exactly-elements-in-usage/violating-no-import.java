class T {
    void f(java.util.List<String> actual) {
        assertThat(actual).containsExactlyElementsIn(ImmutableList.of("a", "b"));
    }
}
