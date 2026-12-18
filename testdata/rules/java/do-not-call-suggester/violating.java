import com.google.errorprone.annotations.CanIgnoreReturnValue;

class Unsupported {
  public void add(String item) {
    throw new UnsupportedOperationException();
  }

  int size() {
    throw new IllegalStateException("never");
  }
}
