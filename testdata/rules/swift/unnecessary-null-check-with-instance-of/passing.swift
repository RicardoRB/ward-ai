func plain(_ value: Any?) -> Bool {
    value is Int
}

func other(_ value: Any?, _ extra: Any?) -> Bool {
    value != nil && extra is Int
}

func either(_ value: Any?) -> Bool {
    value != nil || value is Int
}

let text = "value != nil && value is Int"
// value != nil && value is Int
