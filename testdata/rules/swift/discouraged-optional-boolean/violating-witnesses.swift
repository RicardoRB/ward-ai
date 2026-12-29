struct Plain {
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key) throws {}
}
struct Wrong: KeyedEncodingContainerProtocol {
    mutating func encodeIfPresent(_ value: Bool?, for key: Key) throws {}
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key, strict: Bool) throws {}
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key) -> Bool? { nil }
    mutating func encodeFlag(_ value: Bool?, forKey key: Key) throws {}
}
struct Stored: IteratorProtocol {
    var last: Bool?
    mutating func next() -> Bool? {
        let seen: Bool? = nil
        return seen
    }
}
struct Shared: IteratorProtocol {
    static func next() -> Bool? { nil }
}
class Child: Base {
    override func apply(_ flag: Bool?) {}
}
protocol Toggling {
    func next() -> Bool?
}
extension KeyedEncodingContainer {
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key) throws {}
}
extension IteratorProtocol {
    mutating func next() -> Bool? { nil }
}
