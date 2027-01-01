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
func later(value: @escaping @autoclosure () -> String) { kept = value }
func passOn(make: @escaping @autoclosure () -> String) { later(value: make()) }
func passPlain(make: @escaping () -> String) { later(value: make()) }
func unlabelled(_ value: @escaping @autoclosure () -> Int) { kept = value }
func passUnlabelled(make: @escaping () -> Int) { self.unlabelled(make()) }
func nested(a: @escaping () -> Void) { run { a() } }
func tupled(a: @escaping () -> Void) { let pair = (a, 1) }
func local(a: @escaping () -> Void) { let b = a; b() }
func chained(a: @escaping () -> Int) { a().description.onDone(a) }
func chosen(a: @escaping () -> Void) { let b = flag ? a : nil }
func global(a: @escaping () -> Void) { store = a }
struct Box { var keep: () -> Void; mutating func set(a: @escaping () -> Void) { keep = a } }
