class Screen {
    var delegate: ScreenDelegate?
}
final class Pane {
    var badDelegate: SomeDelegate?
    var allDelegate: [SomeDelegate]
    var boxDelegate: Box<() -> Void>?
}
func build() {
    class Inner { var delegate: ScreenDelegate? }
}
