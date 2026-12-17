class Sizes {
    long gigabytes() {
        return (long) (1.5 * 1024 * 1024 * 1024);
    }

    int random() {
        return (int) (Math.random() * 1000);
    }

    int whole(int value) {
        return (int) 3 * value;
    }

    int product(double scale, int value) {
        return value * (int) 0.5f;
    }

    int roundDown(double scale) {
        return (int) scale + 1;
    }

    String note() {
        // (int) 0.5f * 100
        return "(int) 0.5f * 100";
    }
}
