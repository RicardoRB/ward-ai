class T {
    void f(int arg) {
        throw new IllegalArgumentException("invalid arg: %s");
    }

    void g() {
        throw new IllegalStateException("expected %d items");
    }

    void h() {
        throw new MyError("bad %5.2f");
    }
}
