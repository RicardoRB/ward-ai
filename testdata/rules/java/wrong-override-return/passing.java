import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
interface Source {
  @Nullable String read();

  String peek();
}

@NullMarked
class File implements Source {
  public @Nullable String read() {
    return null;
  }

  public String peek() {
    return "";
  }
}

@NullMarked
class Legacy {
  @org.checkerframework.checker.nullness.compatqual.NullableDecl
  String read() {
    return null;
  }
}

@NullMarked
class Current extends Legacy {
  @Override
  @javax.annotation.CheckForNull
  String read() {
    return null;
  }
}
