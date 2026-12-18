class Tolerances {
  void junit(double actual) {
    assertEquals(Math.PI, actual, 1e-20);
    assertEquals(1.0, actual, 1e-17);
  }

  void truth(double actual) {
    assertThat(actual).isWithin(1e-18).of(Math.E);
    assertThat(actual).isWithin(1e-20).of(2.5);
  }
}
