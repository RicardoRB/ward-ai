import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import javax.inject.Qualifier;

@Qualifier
@Target({ElementType.FIELD, ElementType.PARAMETER, ElementType.METHOD})
@interface Remote {}

@Target(ElementType.TYPE_USE)
@interface Marker {}

// @Qualifier @Target(ElementType.TYPE_USE) @interface Fake {}
final class Texts {
  String text = "@Qualifier @Target(ElementType.TYPE_USE) @interface Fake {}";
}
