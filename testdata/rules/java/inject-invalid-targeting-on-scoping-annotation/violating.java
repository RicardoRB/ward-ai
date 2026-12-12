import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import javax.inject.Scope;

@Scope
@Target(ElementType.TYPE)
@interface PerRequest {}

@Scope
@Target({ElementType.METHOD, ElementType.FIELD})
@interface PerSession {}
