#if os(macOS)
struct Panel {}
#else
struct Other {}
#endif

extension Panel {}

let kText = "struct Other {}"
// struct Commented {}

extension Panel {
    struct Inner {}
}
