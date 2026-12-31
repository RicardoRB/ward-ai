import com.google.common.base.Preconditions;

class T {
    void f(int x, String name) {
        Preconditions.checkArgument(x > 0, "x must be positive: " + x);
        Preconditions.checkState(ready(), "not ready: " + name.length());
        Preconditions.checkNotNull(name, "name of " + id + " is null");
    }
}

class OneVariablePart {
  static final String UNIT = "ms";

  void f(long took, boolean ok) {
    checkState(ok, "took " + UNIT + took); // BAD
  }
}
