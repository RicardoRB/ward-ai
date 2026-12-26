import static com.google.common.util.concurrent.Futures.immediateFuture;

import com.google.common.util.concurrent.Futures;

class Async {
  Object one(Object input, Object executor) {
    return Futures.transformAsync(input, value -> immediateFuture(value), executor);
  }

  Object two(Object input, Object executor) {
    return Futures.transformAsync(input, value -> Futures.immediateFuture(value), executor);
  }
}
