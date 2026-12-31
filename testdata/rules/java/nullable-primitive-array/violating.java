import org.jspecify.annotations.Nullable;

class Buffers {
  @Nullable byte[] data;

  void fill(@Nullable int[] values) {}
}

class TypeUseStill {
  @org.jspecify.annotations.Nullable byte[] data; // BAD
}
