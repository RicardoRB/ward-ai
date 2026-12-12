import com.google.common.base.Preconditions;

class T {
    void f(Object value, Object other) {
        Preconditions.checkNotNull(value, "value is null");
        Preconditions.checkNotNull(value, "other was %s", other);
        Preconditions.checkNotNull(value);
        // Preconditions.checkNotNull(value, "value was %s", value);
        String s = "checkNotNull(value, \"value was %s\", value)";
    }
}
