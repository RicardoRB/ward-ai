import Foundation

public final class Renderer {
    // A private function is not visible.
    private func hidden(compact: Bool) -> String {
        if compact { return "c" }
        return "n"
    }

    fileprivate func shared(compact: Bool) -> String {
        if compact { return "c" }
        return "n"
    }

    // The flag is used for more than a branch: it is passed on.
    func forward(compact: Bool) -> String {
        if compact { return render(compact: compact) }
        return "n"
    }

    // The flag is stored, combined with another condition or compared.
    func stored(compact: Bool) {
        self.mode = compact
    }

    func combined(compact: Bool, wide: Bool) -> String {
        if compact && wide { return "c" }
        return "n"
    }

    func compared(compact: Bool) -> String {
        if compact == true { return "c" }
        return "n"
    }

    // The flag is tested in a loop, which is not a choice between two behaviours.
    func looping(more: Bool) {
        while more { step() }
    }

    // A property of the same name is not the parameter.
    func property(compact: Bool) -> String {
        if self.compact { return "c" }
        return String(compact)
    }

    // Callers never pass a literal.
    func dynamic(verbose: Bool) -> String {
        return verbose ? "v" : "q"
    }

    // Nobody calls it.
    func unused(flag: Bool) -> String {
        return flag ? "a" : "b"
    }

    // An override keeps the signature of its parent.
    override func render(compact: Bool) -> String {
        if compact { return "c" }
        return "n"
    }

    // The parameter is not a Bool.
    func count(limit: Int, text: String?) -> Int {
        return limit > 0 ? limit : 1
    }

    func optional(_ flag: Bool?) -> String {
        return flag == true ? "a" : "b"
    }

    // An inner function is not visible.
    func outer() {
        func inner(on: Bool) -> String {
            return on ? "a" : "b"
        }
        _ = inner(on: true)
    }

    // The same signature declared twice: a call cannot be matched to one of them.
    func twin(on: Bool) -> String { return on ? "a" : "b" }
}

extension Renderer {
    func twin(on: Bool) -> String { return on ? "x" : "y" }
}

private final class Hidden {
    func render(compact: Bool) -> String {
        if compact { return "c" }
        return "n"
    }
}

protocol Draws {
    func draw(filled: Bool)
}

func shadowed(flag: Bool) -> String {
    let flag = flag
    return flag ? "a" : "b"
}

func labelled(_ rows: [String], sorted: Bool) -> [String] {
    return sorted ? rows.sorted() : rows
}

func positional(_ rows: [String], limit: Int = 1, _ sorted: Bool) -> [String] {
    return sorted ? rows.sorted() : rows
}

func run(flag: Bool) {
    let renderer = Renderer()
    _ = renderer.dynamic(verbose: flag)
    _ = renderer.forward(compact: true)
    _ = renderer.combined(compact: true, wide: false)
    _ = renderer.compared(compact: true)
    _ = renderer.property(compact: true)
    _ = renderer.hidden(compact: true)
    _ = renderer.looping(more: true)
    _ = shadowed(flag: true)
    _ = labelled(["a"], sorted: flag)
    _ = positional(["a"], limit: 2, true)
    renderer.stored(compact: true)
    // "export(rows, quiet: true)" in a comment and a string are not calls.
    print("labelled(rows, sorted: true)")
}

// support/Callers.swift calls these names, but never on something known to be the type
final class Silent {
    func trace(all: Bool) {
        if all { print("t") }
    }

    func flush(now: Bool) {
        if now { print("f") }
    }
}

final class Split {
    func merge(hard: Bool) {
        if hard { print("m") }
    }
}

extension Split {
    func merge(left: String, hard: Bool) {
        if hard { print(left) }
    }
}

func publish(_ rows: [String], force: Bool) {
    if force { print(rows) }
}
