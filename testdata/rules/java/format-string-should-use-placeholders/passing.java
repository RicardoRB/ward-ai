import com.google.common.base.Preconditions;

class T {
    void f(int x, String name) {
        Preconditions.checkArgument(x > 0, "x must be positive: %s", x);
        Preconditions.checkArgument(x > 0, "x must be " + "positive");
        Preconditions.checkArgument(x > 0);
        Preconditions.checkArgument(x > 0, message);
        // Preconditions.checkArgument(x > 0, "x must be positive: " + x);
        String s = "Preconditions.checkArgument(x > 0, \"x must be positive: \" + x)";
        other.checkArgument(x > 0, "x " + x);
    }
}

class Constants {
    static final String PREFIX = "p";

    void f(int x) {
        Preconditions.checkArgument(x > 0, PREFIX + " must be positive");
    }
}
