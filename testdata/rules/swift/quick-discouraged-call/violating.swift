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
