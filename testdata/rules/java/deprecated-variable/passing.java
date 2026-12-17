class Registry {
    @Deprecated
    int total;

    @Deprecated
    void legacy(String name) {
        int count = 0;
        String note = "@Deprecated int hidden = 0;";
        // @Deprecated int hidden = 0;
        count++;
    }

    @Deprecated(since = "2")
    static class Old {
    }
}
