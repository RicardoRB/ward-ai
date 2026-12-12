class T {
    void f() {
        try {
            work();
        } catch (Exception e) {
            logger.atWarning().log("Unexpected exception: %s", e);
        }
    }
}
