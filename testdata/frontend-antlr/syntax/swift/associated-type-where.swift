protocol Catalog {
    associatedtype Key: Hashable, CaseIterable where Key.RawValue == String
    associatedtype Value: Equatable = Int where Value: Sendable
}
