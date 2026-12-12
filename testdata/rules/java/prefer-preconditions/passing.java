import com.google.common.base.Preconditions;

class T {
    void f(int x) {
        Preconditions.checkArgument(x >= 0, "x must not be negative");
        if (x < 0) {
            throw new IllegalArgumentException("x must not be negative");
        } else {
            log(x);
        }
        if (x < 0) {
            log(x);
            throw new IllegalArgumentException("x must not be negative");
        }
        if (x < 0) {
            throw new UnsupportedOperationException();
        }
        // if (x < 0) { throw new IllegalArgumentException(); }
        String s = "if (x < 0) { throw new IllegalArgumentException(); }";
    }
}
