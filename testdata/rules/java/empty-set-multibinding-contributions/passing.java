import dagger.Module;
import dagger.Provides;
import dagger.multibindings.ElementsIntoSet;

@Module
class T {
    @Provides
    @ElementsIntoSet
    Set<String> names() {
        return ImmutableSet.of("a");
    }

    @Provides
    @ElementsIntoSet
    Set<String> loaded() {
        Set<String> out = new HashSet<>();
        out.add("a");
        return out;
    }

    @Provides
    Set<String> plain() {
        return new HashSet<>();
    }

    // @ElementsIntoSet Set<String> names() { return new HashSet<>(); }
    String s = "return new HashSet<>();";
}
