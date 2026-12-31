import org.jspecify.annotations.Nullable;

class Buffers {
  byte @Nullable [] data;
  @Nullable String[] names;
  @Nullable Integer boxed;
  // @Nullable byte[] in a comment
  String text = "@Nullable byte[] data";
}

class Declared {
  @javax.annotation.Nullable byte[] data;

  public @org.springframework.lang.Nullable byte[] serialize(@reactor.util.annotation.Nullable byte[] header) {
    return header;
  }
}
