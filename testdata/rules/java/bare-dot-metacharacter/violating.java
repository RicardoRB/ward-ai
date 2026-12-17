class Splits {
    String[] parts(String path) {
        return path.split(".");
    }

    String blank(String path) {
        return path.replaceAll(".", "x");
    }

    String first(String path) {
        return path.replaceFirst(".", "x");
    }
}
