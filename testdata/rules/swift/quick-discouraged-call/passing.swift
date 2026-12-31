import Quick

final class WidgetSpec: QuickSpec {
    override func spec() {
        describe("widget") {
            let limit = 3
            @TestState var widget: Widget! = Widget()
            beforeEach {
                widget = Widget()
                widget.prepare()
            }
            context("inside") {
                itBehavesLike("shared")
            }
            it("works") {
                widget.run()
            }
        }
    }
}

// describe("x") { setup() }
let note = "describe(\"x\") { setup() }"

final class TableSpec: QuickSpec {
    override func spec() {
        describe("table") {
            [1, 2].forEach { number in
                it("handles \(number)") {
                    run(number)
                }
            }
            ["a"].forEach { name in
                context(name) {
                    beforeEach { prepare(name) }
                }
            }
        }
    }
}

final class HookSpec: QuickSpec {
    override func spec() {
        xdescribe("hooks") {
            justBeforeEach { run() }
            afterEach { run() }
            aroundEach { example in example() }
            beforeSuite { run() }
            afterSuite { run() }
            xit("off") { run() }
            fit("only") { run() }
            fcontext("x") { itBehavesLike("shared") }
            #if DEBUG
            it("debug") { run() }
            #endif
        }
    }
}
