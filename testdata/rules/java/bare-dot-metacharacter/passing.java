class Splits {
    String[] parts(String path) {
        return path.split("\\.");
    }

    String[] chars(String path) {
        return path.split("[.]");
    }

    String[] bySeparator(String path) {
        return path.split("..");
    }

    String text() {
        // path.split(".")
        return "path.split(\".\")";
    }

    String join(String path) {
        return path.concat(".");
    }
}
