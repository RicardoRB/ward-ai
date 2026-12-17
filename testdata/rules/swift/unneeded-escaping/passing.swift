func forward(completion: @escaping () -> Void) {
    inner(completion: completion)
}

func later(work: @escaping () -> Void) {
    DispatchQueue.main.async { work() }
}

func giveBack(_ work: @escaping () -> Void) -> () -> Void {
    return work
}

func keep(handler: @escaping () -> Void) {
    stored = handler
}

func notEscaping(done: () -> Void) {
    done()
}

class Cell: Handling {
    func handle(done: @escaping () -> Void) {
        done()
    }
}

// func comment(done: @escaping () -> Void) { done() }
let note = "func text(done: @escaping () -> Void) { done() }"
