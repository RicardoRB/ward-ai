final class Check {
  int pick(boolean flag) {
    if (flag) {
      return 1;
    } else {
      return 2;
    }
  }
  int ternary(boolean flag) {
    return flag ? 1 : 2;
  }
  String wardText65 = "if (a) { x(); } else { x(); }";
  String wardText66 = "flag ? 1 : 1";
  // flag ? 1 : 1
  // if (a) { x(); } else { x(); }
}
