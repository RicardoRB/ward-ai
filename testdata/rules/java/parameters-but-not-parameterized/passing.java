@RunWith(Parameterized.class)
final class T {
  @Parameters
  static Object data() {
    return null;
  }
}

class Inherits extends ParameterizedBase {
  @Parameters
  public static Object[] data() {
    return null;
  }
}
