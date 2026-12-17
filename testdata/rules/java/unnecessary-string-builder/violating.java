class Joiner {
    String label(String name, int count) {
        return new StringBuilder().append(name).append(": ").append(count).toString();
    }

    String bare(String name) {
        return new StringBuilder("id-").append(name).toString();
    }

    String legacy(String name) {
        return new StringBuffer().append(name).append('!').toString();
    }
}
