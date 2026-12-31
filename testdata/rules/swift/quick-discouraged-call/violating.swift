import Quick

final class WidgetSpec: QuickSpec {
    override func spec() {
        describe("widget") {
            let widget = Widget()
            widget.prepare()
            it("works") {
                widget.run()
            }
        }
    }
}

final class TableSpec: QuickSpec {
    override func spec() {
        describe("table") {
            [1, 2].forEach { number in
                prepare(number)
            }
            [1, 2].forEach { number in
                let value = make(number)
                it("handles \(number)") {
                    run(value)
                }
            }
        }
    }
}
