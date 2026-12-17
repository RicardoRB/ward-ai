import com.google.common.base.Preconditions;

class T {
    void f(int x) {
        if (x < 0) {
            throw new IllegalArgumentException("x must not be negative");
        }
        if (!ready()) throw new IllegalStateException();
    }
}
