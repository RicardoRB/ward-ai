import java.util.List;

class Violating {
  java.util.List<String> names;
  java.lang.String text;
}

record Req(@Size(max = Req.MAX) String code) {
  static final int MAX = 10;
}

class Calls {
  static int one() {
    return 1;
  }

  int two() {
    return Calls.one() + 1;
  }
}
