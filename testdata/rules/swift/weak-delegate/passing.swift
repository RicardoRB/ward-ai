class Screen {
    weak var delegate: ScreenDelegate?
}
// var delegate: ScreenDelegate?
let ward1032_0 = "var delegate: ScreenDelegate?"
struct App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) var appDelegate: AppDelegate
    @NSApplicationDelegateAdaptor var macDelegate: AppDelegate
    var onDelegate: (() -> Void)?
    var makeDelegate: () -> ScreenDelegate
    var computedDelegate: ScreenDelegate? { nil }
    var delegateNotified: Bool
    var listener: ScreenDelegate?

    func attach() {
        var delegate: ScreenDelegate
        delegate = Screen()
        run { var innerDelegate: ScreenDelegate? }
    }
}
protocol Owning {
    var delegate: ScreenDelegate? { get }
}
