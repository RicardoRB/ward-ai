final class ModifierOrderPassing {
  @Deprecated public static void old() {}
  private static final int X = 1;
  protected abstract void hook();
}
class TypeUse {
  private @Marker Value held;
  public static @Marker Value make(final @Marker Value input) { return input; }
  public @Marker <T extends Value> T pick(Class<T> type) { return null; }
  void local() {
    final @Marker Value v = null;
  }
}
