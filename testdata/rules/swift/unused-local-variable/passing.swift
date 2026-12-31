func compute() -> Int {
    let used = 1
    return used + 1
}

func describe() -> String {
    let duration = 3
    let unit = "s"
    return "took \(duration)\(unit)"
}

func report() {
    let result = load()
    print("""
        received: \(String(describing: result))
        """)
}

func totals(of sales: [Int]) -> Int {
    var previous: Int?
    var sum = 0
    for sale in sales {
        if let previous = previous {
            sum += previous
        }
        previous = sale
    }
    return sum
}

func httpVersion() -> String {
    #if os(Linux)
    let version = "HTTP/1.1"
    #else
    let version = String(describing: 1.1)
    #endif
    return version
}

func tracked(session: Session?) {
    var current: Session? = session
    #if compiler(>=6.2)
    weak let weakSession = current
    #else
    weak var weakSession = current
    #endif
    current = nil
    print(weakSession as Any)
}

func resetAll() {
    let counters = makeCounters()
    for counters in counters {
        counters.reset()
    }
}

struct Menu {
    var body: some View {
        @Bindable var model = Model.shared
        return Toggle("on", isOn: $model.enabled)
    }
}

final class Loader {
    func load() {
        fetch { [weak self] in
            guard let `self` = self else { return }
            self.finish()
        }
    }

    func reload() {
        fetch { [weak self] in
            if let `self` = self {
                print("\(self.name)")
            }
        }
    }

    func again() {
        fetch { [weak self] in
            guard let `self` = self else { return }
            print(self)
        }
    }
}

func banner() -> String {
    let major = 6
    let minor = 2
    let name = "ward"
    let single = #"v \#(major).\#(minor)"#
    let double = ##"x \##(name)"##
    return single + double
}

func block() -> String {
    let total = 3
    return #"""
        total: \#(total) and \(total)
        """#
}

func skip() {
    let (first, _) = pair()
    let _ = first
    let _unused = 1
}
