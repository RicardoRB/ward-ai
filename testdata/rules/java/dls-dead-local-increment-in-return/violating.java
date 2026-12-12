final class Check {
  int next(int count) {
    return count++;
  }
}

final class Local {
  int next() {
    int count = 0;
    return count++;
  }
}
