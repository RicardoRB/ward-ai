final class Pools {
  Object pool() {
    return new ScheduledThreadPoolExecutor(1);
  }
}

final class Idle {
  Object pool() {
    return new ScheduledThreadPoolExecutor(0);
  }
}
