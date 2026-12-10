class Sample {
  private void readObject(final ObjectInputStream in) {
    restore();
  }

  void restore() {}
}
