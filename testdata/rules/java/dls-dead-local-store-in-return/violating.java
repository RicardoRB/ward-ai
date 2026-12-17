class InReturn {
  int bad(int a) {
    int x = a;
    return x = a + 1;
  }
}
class InReturnParameter {
  int twice(int a) {
    return a *= 2;
  }
}
