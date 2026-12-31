final class T {
  @DataPoint static int one = 1;
}

class Plain {}

class OfPlain extends Plain {
  @Theory public void t(int a) {}
}
