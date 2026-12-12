import static com.google.common.truth.Truth.assertThat;
import com.google.common.collect.ImmutableList;

class T {
    void f(java.util.List<String> actual) {
        assertThat(actual).containsExactlyElementsIn(ImmutableList.of("a", "b"));
        assertThat(actual).containsExactlyElementsIn(Lists.newArrayList("a", "b"));
        assertThat(actual).containsAtLeastElementsIn(Arrays.asList(1, 2));
    }
}
