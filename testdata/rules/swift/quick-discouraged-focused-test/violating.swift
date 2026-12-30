fit("works") { }
fcontext("case \(index)") { }
fdescribe("group", closure: nil) { }

fit(longDescription) { }

struct Layout { func fit(_ size: Int) -> Int { size } }
class SizeSpec: QuickSpec {
    override func spec() {
        fit("x") { }
    }
}

func makeHelpers() {
    func fit(_ text: String, body: () -> Void) {}
}
struct Ruler {
    func fdescribe(_ text: String, body: () -> Void) {}
}
final class OutsideSpec: QuickSpec {
    override class func spec() {
        fit("is focused") {}
        fdescribe("is focused") {}
    }
}
