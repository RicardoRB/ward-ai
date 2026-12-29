import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Lookup {
  String find(String key) {
    if (key.isEmpty()) {
      return null;
    }
    return key;
  }

  @Nullable String declared() {
    return null;
  }

  void refuse() {
    throw new IllegalStateException();
  }

  private void maybe(boolean bad) {
    if (bad) {
      throw new IllegalStateException();
    }
  }

  private void fail() {
    throw new IllegalStateException();
  }

  String afterOverridable() {
    refuse();
    return null;
  }

  String afterAGuard(boolean bad) {
    maybe(bad);
    return null;
  }

  String afterAFailInAnotherBlock(boolean bad) {
    if (bad) {
      fail();
    }
    return null;
  }

  String beforeAFail(boolean bad) {
    if (bad) {
      return null;
    }
    fail();
    return "";
  }
}
