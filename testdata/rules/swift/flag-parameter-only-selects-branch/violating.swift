import Foundation

public final class Renderer {
    public func render(_ items: [String], compact: Bool) -> String {
        if compact {
            return items.joined(separator: ",")
        }
        return items.joined(separator: "\n")
    }

    func title(_ bold: Bool = false) -> String {
        return bold ? "BOLD" : "plain"
    }

    open func label(_ text: String, upper: Bool) -> String {
        guard !upper else { return text.uppercased() }
        return text
    }

    func pick(first: String, second: String, useFirst: Bool) -> String {
        let chosen = useFirst ? first : second
        return chosen
    }

    func choose(_ yes: String, _ no: String, withYes: Bool) -> String {
        var chosen = ""
        chosen = withYes ? yes : no
        return chosen
    }
}

func export(_ rows: [String], quiet: Bool) {
    if !quiet {
        print(rows)
    }
}

func run() {
    let renderer = Renderer()
    _ = renderer.render(["a"], compact: true)
    _ = renderer.title(true)
    _ = renderer.label("x", upper: false)
    _ = renderer.pick(first: "a", second: "b", useFirst: true)
    _ = renderer.choose("y", "n", withYes: false)
    export(["r"], quiet: true)
}
