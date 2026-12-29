struct Encoding: KeyedEncodingContainerProtocol {
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key) throws {}
}
struct Extended {}
extension Extended: KeyedEncodingContainerProtocol {
    mutating func encodeIfPresent(_ value: Bool?, forKey: Key) throws {}
}
struct Split {
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Self.Key) throws {}
}
extension Split: KeyedEncodingContainerProtocol {}
extension Outer.Inner: KeyedEncodingContainerProtocol {
    mutating func encodeIfPresent(_ value: Bool?, forKey key: Key) throws {}
}
struct Qualified: Swift.IteratorProtocol {
    mutating func next() -> Bool? { nil }
}
struct Several: Equatable, IteratorProtocol, Sendable {
    public mutating func next() -> Bool? { nil }
}
class Source: IteratorProtocol {
    func next() -> Bool? { nil }
}
class Replay: Source {
    override func next() -> Bool? { nil }
}
protocol Feed: IteratorProtocol {}
struct Ticker: Feed {
    mutating func next() -> Bool? { nil }
}
struct Decoding<Key: CodingKey>: KeyedDecodingContainerProtocol {
    func decodeIfPresent(_ type: Bool.Type, forKey key: Key) throws -> Bool? { nil }
}
struct Sequential: UnkeyedDecodingContainer {
    mutating func decodeIfPresent(_ type: Bool.Type) throws -> Bool? { nil }
}
struct Stream: AsyncIteratorProtocol {
    mutating func next() async throws -> Bool? { nil }
    mutating func next(isolation actor: isolated (any Actor)?) async throws -> Bool? { nil }
}
struct Flags: SetAlgebra {
    mutating func remove(_ member: Bool) -> Bool? { nil }
    mutating func update(with newMember: Element) -> Bool? { nil }
}
