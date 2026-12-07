interface Source {
  void frobnicate();
}

/** {@inheritDoc} */
final class Derived implements Source {
  /** {@inheritDoc} */
  @Override
  public void frobnicate() {}

  /** {@inheritDoc} */
  @Override
  public String toString() {
    return "";
  }
}

final class Plain {
  /** {@inheritDoc} */
  public String toString() {
    return "";
  }

  Object anonymous() {
    return new Runnable() {
      /** {@inheritDoc} */
      public void run() {}
    };
  }
}
