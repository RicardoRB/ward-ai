class Factory {
    Runnable create(String name) throws Exception {
        return (Runnable) Class.forName(name).getDeclaredConstructor().newInstance();
    }

    Runnable build(Class<?> type) throws Exception {
        return (Runnable) type.getConstructor().newInstance();
    }
}
