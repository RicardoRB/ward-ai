import com.google.inject.util.Modules;

class T {
    Object m = Modules.combine(a(), Modules.combine(b(), c()));
}
