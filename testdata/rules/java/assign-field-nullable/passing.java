import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Holder {
  private String name = "";
  private @Nullable String other;

  void first(@Nullable String value) {
    if (value != null) {
      this.name = value;
    }
    other = value;
    other = null;
  }

  void second(@Nullable String name) {
    name = null;
  }
}

@NullMarked
class Compat {
  @org.checkerframework.checker.nullness.compatqual.NullableDecl private String kept;

  void clear() {
    kept = null;
  }

  void copy(@org.checkerframework.checker.nullness.compatqual.NullableDecl String value) {
    this.kept = value;
  }
}
