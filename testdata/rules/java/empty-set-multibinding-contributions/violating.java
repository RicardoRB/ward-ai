import dagger.Module;
import dagger.Provides;
import dagger.multibindings.ElementsIntoSet;

@Module
class T {
    @Provides
    @ElementsIntoSet
    Set<String> names() {
        return new HashSet<>();
    }

    @Provides
    @ElementsIntoSet
    static Set<Integer> numbers() {
        return Collections.emptySet();
    }
}
