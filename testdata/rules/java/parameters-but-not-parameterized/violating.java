final class T {
  @Parameters
  static Object data() {
    return null;
  }
}

class Plain {}

class OfPlain extends Plain {
  @Parameters
  public static Object[] data() {
    return null;
  }
}
