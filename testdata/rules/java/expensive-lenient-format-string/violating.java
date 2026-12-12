import com.google.common.base.Preconditions;

class T {
    void run(int n) {
        Preconditions.checkArgument(n > 0, String.format("bad %d", n));
        Preconditions.checkState(n < 9, String.format("late %d", n));
    }
}
