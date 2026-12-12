class T {
    void f(int arg) {
        throw new IllegalArgumentException(String.format("invalid arg: %s", arg));
    }

    void g() {
        throw new IllegalStateException("50% done");
    }

    void h() {
        throw new IllegalStateException("100%");
    }

    void i() {
        throw new IllegalStateException("no format here");
    }

    void j() {
        throw new Problem("invalid arg: %s");
    }

    // throw new IllegalArgumentException("invalid arg: %s");
    String s = "new IllegalArgumentException(\"invalid arg: %s\")";
}
