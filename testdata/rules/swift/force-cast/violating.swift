let number = value as! Int

class Bridge {
    public @objc func run(_ value: Any) { _ = value as! Int }
}

public @objc class Exported {
    #warning("todo")
    let first = source as! Int
}

struct Buffer<let count: Int> {
    var wrapped: Int {
        init(newValue) { stored = newValue }
        get { source as! Int }
        set { stored = newValue }
    }
}

func pick(_ block: Any) {
    switch block {
    case (let call as () -> Int)?: _ = block as! Int
    default: break
    }
}
