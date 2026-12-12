class T {
    Object f() {
        try {
            return Class.forName("x").newInstance();
        } catch (ReflectiveOperationException e) {
            throw new LinkageError("x", e);
        }
    }

    Object g() {
        try {
            return run();
        } catch (IllegalStateException e) {
            throw new AssertionError(e);
        }
    }

    Object h() {
        try {
            return Class.forName("x");
        } catch (ClassNotFoundException e) {
            // throw new AssertionError(e);
            String s = "throw new AssertionError(e);";
            return s;
        }
    }
}
