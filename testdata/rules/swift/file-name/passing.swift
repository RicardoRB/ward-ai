#if os(macOS)
struct Panel {}
#else
struct Other {}
#endif

extension Panel {}

let text = "struct Other {}"
// struct Commented {}
