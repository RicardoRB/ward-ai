import java.util.ArrayList;

final class Counters {
  void run(int base) {
    int count = 0;
    var name = "text";
    var list = new ArrayList<String>();
    var sum = base + 1;
    var boxed = Integer.valueOf(1);
    var nothing = (Object) null;
    var cast = (Integer) base;
  }

  // var count = 0; is only a comment
  String text = "var count = 0;";
}
