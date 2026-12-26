class Async {
  Object one(Object input, Object executor) {
    return Futures.transformAsync(input, value -> immediateFuture(value), executor);
  }
}
