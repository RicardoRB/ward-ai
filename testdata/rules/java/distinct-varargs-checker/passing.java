import com.google.common.collect.ImmutableSet;
import java.util.Set;

class T {
    void f(String a, String b) {
        Object s = ImmutableSet.of(a, b);
        Object t = Set.of("x", "y");
        Object u = ImmutableSet.of(next(), next());
        Object v = ImmutableList.of(a, a);
        // ImmutableSet.of(a, a)
        String text = "ImmutableSet.of(a, a)";
    }
}
