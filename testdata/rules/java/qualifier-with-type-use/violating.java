import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import javax.inject.Qualifier;

@Qualifier
@Target({ElementType.FIELD, ElementType.TYPE_USE})
@interface Remote {}

@Qualifier
@Target(ElementType.TYPE_PARAMETER)
@interface Local {}
