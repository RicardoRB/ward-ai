protocol Value {}

func process<
    C: Value
>
(value: C) -> Bool {
    true
}

func convert<T>
(_ value: T) -> T {
    value
}
