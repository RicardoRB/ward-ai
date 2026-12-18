import java.util.Comparator;
import java.util.List;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.stream.Stream;

class MethodRef {
  Stream<Integer> filter(Stream<Integer> xs, Predicate<Integer> predicate) {
    return xs.filter(predicate::test);
  }

  void sort(List<String> names, Comparator<String> order) {
    names.sort(order::compare);
  }

  Stream<String> map(Stream<Integer> xs, Function<Integer, String> convert) {
    return xs.map(convert::apply);
  }
}
