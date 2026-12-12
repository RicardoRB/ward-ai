import com.google.common.collect.ImmutableSet;

class T {
    void f(String a, String b) {
        Object s = ImmutableSet.of(a, b, b);
        Object t = ImmutableSet.of("x", "y", "x");
        Object u = ImmutableSet.of(a, b, a, b);
    }
}
