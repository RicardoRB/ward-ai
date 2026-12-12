class Config {
  void chained(Object http) throws Exception {
    http.headers().frameOptions().disable();
  }
}
