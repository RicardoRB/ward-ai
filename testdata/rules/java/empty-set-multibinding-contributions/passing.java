import dagger.Module;
import dagger.Provides;
import dagger.multibindings.ElementsIntoSet;
import dagger.multibindings.Multibinds;

@Module
abstract class FeatureModule {
  @Multibinds
  abstract Set<Feature> features();

  @Provides
  @ElementsIntoSet
  static Set<Extra> some() {
    return new HashSet<>(defaults());
  }

  @Provides @ElementsIntoSet static Set<Other> one() { return ImmutableSet.of(OTHER); }

  @Provides @ElementsIntoSet static Set<More> logged() {
    log();
    return new HashSet<>();
  }

  @Provides static Set<Plain> plain() { return new HashSet<>(); }
  // @ElementsIntoSet static Set<A> a() { return new HashSet<>(); }
  static final String TEXT = "@ElementsIntoSet return new HashSet<>();";
}
