class Copy {
  void a(int[] src) {
    int total = 0;
    for (int i = 0; i < src.length; i++) {
      total += src[i];
    }
  }
  String wardText12 = "for (int i = 0; i < n; i++) a[i] = b[i];";
  // for (int i = 0; i < n; i++) a[i] = b[i];
}
