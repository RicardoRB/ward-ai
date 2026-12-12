import static com.google.common.truth.Truth.assertThat;
import com.google.common.collect.ImmutableList;

class T {
    void f(java.util.List<String> actual, java.util.List<String> expected) {
        assertThat(actual).containsExactly("a", "b");
        assertThat(actual).containsExactlyElementsIn(expected);
        assertThat(actual).containsExactlyElementsIn(ImmutableList.copyOf(expected));
        assertThat(actual).containsExactlyElementsIn(Arrays.asList(array));
        // assertThat(actual).containsExactlyElementsIn(ImmutableList.of("a", "b"));
        String s = "containsExactlyElementsIn(ImmutableList.of(a, b))";
    }
}
