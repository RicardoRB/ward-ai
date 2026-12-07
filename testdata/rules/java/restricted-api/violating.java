class Sample {
  void run(Api api) {
    api.dangerous();
  }

  @Allowed
  void permitted(Api api) {
    api.dangerous();
  }
}

class Api {
  @com.google.errorprone.annotations.RestrictedApi(explanation = "internal only", allowlistAnnotations = {Allowed.class})
  void dangerous() {}
}
