// passes
final class Check {
  Object test(Object name) {
    return Objects.requireNonNull(name, "name");
  }
  Object own(Object name, Object timeout) {
    return ArgumentUtils.requireNonNull("timeout", timeout);
  }
  Object guava(Object name) {
    return Preconditions.checkNotNull(name, "name");
  }
  Object other(Object timeout) {
    return Checks.requireNonNull("timeout", timeout);
  }
}
