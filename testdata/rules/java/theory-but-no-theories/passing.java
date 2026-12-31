@RunWith(Theories.class)
final class T {
  @DataPoint static int one = 1;
}

class Inherits extends TheoriesBase {
  @Theory public void t(int a) {}
}

abstract class Shared {
  @Theory public void t(int a) {}
}
