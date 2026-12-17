class Sizes {
    long gigabytes() {
        return (long) 1.5 * 1024 * 1024 * 1024;
    }

    int random() {
        return (int) Math.random() * 1000;
    }

    int half(int value) {
        return (int) 0.5f * value;
    }
}
