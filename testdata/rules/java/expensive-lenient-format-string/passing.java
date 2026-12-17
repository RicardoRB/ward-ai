import com.google.common.base.Preconditions;

class T {
    void run(int n) {
        // Preconditions.checkArgument(n > 0, String.format("bad %d", n));
        String s = "Preconditions.checkArgument(n > 0, String.format(\"bad %d\", n))";
        Preconditions.checkArgument(n > 0, "bad %s", n);
        Preconditions.checkArgument(n > 0);
        String.format("bad %d", n);
    }
}
