import static com.google.common.truth.Truth.assertThat;

class T {
    void f() {
        int expected = 1;
        assertThat(compute()).isEqualTo(expected);
        assertThat(expectation).isEqualTo(1);
        assertThat(unexpected).isEqualTo(1);
        // assertThat(expected).isEqualTo(compute());
        String s = "assertThat(expected).isEqualTo(compute())";
        assertThat(expected).isGreaterThan(0);
    }
}
