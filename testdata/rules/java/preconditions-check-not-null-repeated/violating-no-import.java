final class Holder {
  Holder(Object value) {
    checkNotNull(value, value);
  }

  private static Object checkNotNull(Object first, Object second) {
    return first;
  }
}
