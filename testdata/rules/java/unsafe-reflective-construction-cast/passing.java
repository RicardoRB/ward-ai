class Factory {
    Runnable create(String name) throws Exception {
        return Class.forName(name).asSubclass(Runnable.class).getDeclaredConstructor().newInstance();
    }

    Object plain(String name) throws Exception {
        return Class.forName(name).getDeclaredConstructor().newInstance();
    }

    Runnable make() {
        return (Runnable) new Object();
    }

    String text() {
        // (Runnable) Class.forName(name).getDeclaredConstructor().newInstance()
        return "(Runnable) Class.forName(name).getDeclaredConstructor().newInstance()";
    }
}
