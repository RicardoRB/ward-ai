final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    Integer a = 1;
    Object o = a;
  }
  String wardText45 = "Integer.valueOf(x.intValue())";
  // Integer.valueOf(x.intValue());
}

final class Node {
  boolean booleanValue() {
    return true;
  }

  int intValue() {
    return 1;
  }

  Object reboxed(Node node, Number number, java.util.concurrent.atomic.AtomicInteger count) {
    Object flag = Boolean.valueOf(node.booleanValue());
    Object size = Integer.valueOf(node.intValue());
    Object wide = Integer.valueOf(count.intValue());
    Long other = 1L;
    Object narrowed = Integer.valueOf(other.intValue());
    return Double.valueOf(number.doubleValue());
  }
}
