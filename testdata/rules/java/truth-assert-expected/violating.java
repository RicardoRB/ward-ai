import static com.google.common.truth.Truth.assertThat;

class T {
    void f() {
        int expected = 1;
        assertThat(expected).isEqualTo(compute());
        assertThat(expectedName).isEqualTo(name());
    }
}
