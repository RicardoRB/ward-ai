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
