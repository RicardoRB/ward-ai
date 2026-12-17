record Point(@Deprecated int x, int y) {
    // record Point(@Override int x)
    static final String S = "record Point(@Override int x)";

    @Override
    public int x() {
        return x;
    }
}
