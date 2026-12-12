class Service {
  void call(long token) {
    Binder.restoreCallingIdentity(token);
  }
}
