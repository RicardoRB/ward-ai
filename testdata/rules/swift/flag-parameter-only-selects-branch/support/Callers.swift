final class Uses {
    private let screen: Screen = Screen()
    private var other = Screen()

    func run(given: Screen, maybe: Screen?) {
        let local = Screen()
        local.draw(bold: true)
        self.screen.clear(all: false)
        Screen().scroll(up: true)
        Screen.beep(loud: true)
        given.move(fast: true)
        maybe?.paint(deep: true)
        other.zoom(close: true)
        announce(["a"], shout: true)
    }

    // none of these receivers is known
    func unknown(items: [Mystery], printer: Printer) {
        make().trace(all: true)
        items.forEach { item in item.trace(all: true) }
        Silent.shared.flush(now: true)
        let found = make()
        found.trace(all: true)
        for item in items { item.flush(now: true) }
        printer.flush(now: true)
        trace(all: true)
        Split().merge(hard: true)
        printer.publish([], force: true)
    }

    func publish(_ rows: [String]) {}
}

extension Screen {
    func refresh() {
        dim(dark: true)
    }
}
