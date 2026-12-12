import com.google.common.base.Preconditions;

class T {
    void f(Object value, Object other) {
        Preconditions.checkNotNull(value, "value was %s", value);
        Preconditions.checkNotNull(other, "other: " + other);
    }
}
