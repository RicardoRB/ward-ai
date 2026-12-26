class FooSubject extends Subject {
  void hasName(String expected) {
    assertThat(actual().name()).isEqualTo(expected);
  }
}
