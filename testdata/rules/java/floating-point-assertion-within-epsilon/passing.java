class Tolerances {
  void junit(double actual) {
    assertEquals(Math.PI, actual, 1e-6);
    assertEquals(1.0e-30, actual, 1e-40);
    assertEquals(0.5, actual, 1e-20);
    assertEquals(Math.PI, actual, 0.0);
  }

  void truth(double actual) {
    assertThat(actual).isWithin(1e-6).of(Math.E);
    assertThat(actual).isWithin(1e-20).of(1e-10);
  }
}
