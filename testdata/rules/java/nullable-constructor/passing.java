import org.jspecify.annotations.Nullable;

class Holder {
  @Nullable String name;

  Holder() {}

  @Nullable String find() {
    // @Nullable Holder() {} is not a constructor here
    String text = "@Nullable Holder() {}";
    return name;
  }
}
