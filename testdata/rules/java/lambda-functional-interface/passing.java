import java.util.function.Function;
import java.util.function.IntUnaryOperator;

class Maths {
  IntUnaryOperator doubler = x -> x * 2;
  Function<String, Integer> length = String::length;
  Function<Integer, String> label = String::valueOf;
  // Function<Integer, Integer> in a comment
  String text = "Function<Integer, Integer>";
}
