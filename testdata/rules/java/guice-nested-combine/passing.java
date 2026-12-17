import com.google.inject.util.Modules;

class T {
    // Modules.combine(a(), Modules.combine(b(), c()))
    String s = "Modules.combine(a(), Modules.combine(b(), c()))";
    Object flat = Modules.combine(a(), b(), c());
    Object other = Modules.combine(a(), Modules.override(b()).with(c()));
}
