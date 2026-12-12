class Passing {
  /**
   * How many entries the cache keeps.
   *
   * @see #resize(int)
   * @since 3
   * @deprecated use the size of the pool
   */
  int limit;

  // @param limit the entry limit
  String note = "@return the limit";

  /**
   * Sets the limit.
   *
   * @param limit the entry limit
   * @return the previous limit
   */
  int resize(int limit) {
    return limit;
  }
}
