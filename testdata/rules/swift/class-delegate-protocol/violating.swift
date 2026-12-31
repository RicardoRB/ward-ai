protocol FooDelegate {}
protocol BarDelegate: Baz {}
protocol TabDelegate: Equatable {}
protocol TreeDelegate: Sendable {}
protocol ItemDelegate where Self.ID: AnyObject {}
