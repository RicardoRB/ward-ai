class T {
    Object f() {
        try {
            return Class.forName("x").newInstance();
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    Object g() {
        try {
            return Class.forName("x");
        } catch (ClassNotFoundException | RuntimeException e) {
            log(e);
            throw new AssertionError("missing", e);
        }
    }
}
