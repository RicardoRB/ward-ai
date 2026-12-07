














class Sample {
  void run(Api api) {
    api.dangerous();
  }

  @Warned
  void soft(Api api) {
    api.dangerous();
  }

  void other(Api api) {
    api.safe();
  }
}

class Api {
  @com.google.errorprone.annotations.RestrictedApi(explanation = "internal only", allowedOnPath = ".*passing\\.java")
  void dangerous() {}

  void safe() {}
}
