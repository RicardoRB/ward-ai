class App {
  fun a(p: String, q: String?) {
    val useP = p
    val useQ = q
  }
  fun b(c: String?) {
    val early = c
    if (c != null) {
        val late = c
    }
  }
  fun c(c: String?) {
    val lit = "x"
    val alias = c
    val nothing = null
    val useLit = lit
    val useAlias = alias
    val useNothing = nothing
  }
  fun d(x: Any) {
    val t = java.util.Objects.toString(x)
  }
  fun e(p: String?) {
    var vNul: String? = p
    val useVar = vNul
    var vOk = "x"
    val useOk = vOk
  }
  fun <T> g(t: T) = t?.hashCode()
  fun h(x: Alias) = x?.length
  fun i(s: String?) = s?.length
  fun j(a: String?, b: Throwable, c: Call, v: String) {
    val t = "${a?.length} ${b.cause?.message} ${c.principal<String>()?.length}"
    val u = "${v?.length}"
  }
  fun k(p: String) {
    val a = p?.length
    val x = "a"
    val b = x?.length
    requireNotNull(p)
    val y: String? = null
    val z = y ?: return
  }
}
class B<T>(val n: T) { fun f(t: T) = t?.hashCode() }
class Call {
  fun <T : Any> principal(): T? = null
}
