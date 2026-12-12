import dagger.Module;
import dagger.Provides;
import dagger.multibindings.ElementsIntoSet;

@Module
final class FeatureModule {
  @Provides
  @ElementsIntoSet
  static Set<Feature> none() {
    return new HashSet<>();
  }

  @Provides @ElementsIntoSet static Set<Extra> extra() { return Collections.emptySet(); }

  @Provides @ElementsIntoSet static Set<Other> other() { return ImmutableSet.of(); }
}
