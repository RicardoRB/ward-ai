import java.util.List;

record Pixels(List<Integer> values) {}

record Named(String label, long count) {}

class Holder {
  void run(int[] values) {}
  String wardText5 = "record R(int[] a) {}";
  // record R(int[] a) {}
}
