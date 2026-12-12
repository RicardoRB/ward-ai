@Module
class T {
    @Provides
    @ElementsIntoSet
    Set<String> names() {
        return new HashSet<>();
    }
}
