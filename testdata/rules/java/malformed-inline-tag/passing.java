class Passing {
  /**
   * Returns the size, see {@link #count()} and {@code count}.
   */
  int size() {
    return count();
  }

  int count() {
    return 0;
  }

  // see @{link #count()} and { @code count}
  String note = "see @{link #count()} and { @code count}";
}
