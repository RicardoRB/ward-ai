import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.function.Predicate;
import java.util.function.Supplier;
import java.util.stream.Stream;

class MethodRefPassing {
  Stream<Integer> direct(Stream<Integer> xs, Predicate<Integer> predicate) {
    return xs.filter(predicate);
  }

  Stream<Integer> negated(Stream<Integer> xs, Predicate<Integer> predicate) {
    return xs.filter(predicate.negate()::test);
  }

  Stream<Integer> other(Stream<Integer> xs, Predicate<Integer> predicate) {
    return xs.filter(predicate::negate);
  }

  Object adapted(ExecutorService pool, Supplier<String> supplier) {
    return pool.submit((Callable<String>) supplier::get);
  }

  Stream<String> ownMethod(Stream<Integer> xs) {
    return xs.map(this::describe);
  }

  Stream<String> typeName(List<Integer> xs) {
    return xs.stream().map(String::valueOf);
  }

  String describe(Integer i) {
    return "x";
  }
}
