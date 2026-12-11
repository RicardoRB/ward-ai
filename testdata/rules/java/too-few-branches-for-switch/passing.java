class Branches {
  int a(int x) {
    switch (x) {
      case 1:
        return 1;
      case 2:
        return 2;
      default:
        return 0;
    }
  }
}

final class QuotedJavaTooFewBranchesForSwitch {
  // switch (x) {
  private String quoted = "switch (x) {";
}
