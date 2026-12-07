final class DeprecatedViolations {
  /** Old call.
   * @deprecated use run instead */
  void old() {}

  /** Near miss: another annotation whose name starts with the same text.
   * @deprecated use run instead */
  @DeprecatedLater void near() {}

  @interface DeprecatedLater {}
}
