class Order {
  @Override
  public String toString() {
    return "order";
  }

  @Deprecated
  static void old() {}

  public static @Nullable String name() {
    return null;
  }

  @SuppressWarnings("unchecked") final Object cast = null;
}

final class QuotedOrder {
  // public @Override String toString()
  private String quoted = "public @Override String toString()";
}
