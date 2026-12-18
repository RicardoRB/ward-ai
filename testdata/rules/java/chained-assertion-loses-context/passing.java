class FooSubject extends Subject {
  void hasName(String expected) {
    check("name()").that(actual().name()).isEqualTo(expected);
  }
}

class FooTest {
  void name() {
    assertThat(foo.name()).isEqualTo("x");
  }
}
