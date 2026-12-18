import com.google.common.util.concurrent.Futures;

class Async {
  Object one(Object input, Object executor) {
    return Futures.transformAsync(input, value -> service.lookup(value), executor);
  }

  Object two(Object input, Object executor) {
    return Futures.transform(input, value -> value, executor);
  }
}
