import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import javax.inject.Scope;

@Scope
@Target({ElementType.TYPE, ElementType.METHOD})
@interface PerRequest {}

@Scope
@interface Unrestricted {}

@Target(ElementType.TYPE)
@interface NotAScope {}

// @Scope @Target(ElementType.TYPE) @interface Fake {}
final class Texts {
  String text = "@Scope @Target(ElementType.TYPE) @interface Fake {}";
}
