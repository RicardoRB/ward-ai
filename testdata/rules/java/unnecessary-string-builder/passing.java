class Joiner {
    String label(String name, int count) {
        return name + ": " + count;
    }

    String reversed(String name) {
        return new StringBuilder(name).reverse().toString();
    }

    String reversedAfter(String name) {
        return new StringBuilder().append(name).reverse().toString();
    }

    String loop(String[] names) {
        StringBuilder out = new StringBuilder();
        for (String name : names) {
            out.append(name);
        }
        return out.toString();
    }

    String copy(String name) {
        return new StringBuilder(name).toString();
    }

    String wrappedInAnotherBuilder(String text) {
        return new java.util.StringJoiner(",").add(new StringBuilder(text)).toString();
    }

    String freshString() {
        // the builder makes a new String object; "tr" + "ue" would be the pooled constant
        return new StringBuilder("tr").append("ue").append('!').toString();
    }

    String text() {
        // new StringBuilder().append("a").toString()
        return "new StringBuilder().append(\"a\").toString()";
    }
}
