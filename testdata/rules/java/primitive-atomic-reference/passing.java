import java.util.concurrent.atomic.AtomicReference;

class Counters {
  AtomicReference<String> name = new AtomicReference<>("");
  AtomicReference<int[]> counts;
  // AtomicReference<Integer> in a comment
  String text = "AtomicReference<Integer>";
}
