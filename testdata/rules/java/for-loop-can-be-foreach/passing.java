final class Helpers {
  int total(int[] values) {
    int sum = 0;
    for (int i = 0; i < values.length; i++) {
      sum += values[i] * i;
    }
    return sum;
  }

  int compact(char[] chars, char remove) {
    int kept = 0;
    for (int i = 0; i < chars.length; i++) {
      if (chars[i] != remove) {
        chars[kept++] = chars[i];
      }
    }
    return kept;
  }
}
