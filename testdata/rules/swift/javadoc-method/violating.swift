/**
 * Adds two numbers.
 * - Parameter a: first number.
 * - Parameter b: second number.
 */
func add(a: Int, b: Int) -> Int { a + b }

/// Converts the value.
///
/// - Parameters:
///   - value: The value to convert
/// - Returns: The converted value.
func convert(value: Double, clamped: Bool) -> Double { value }

/// Runs the closure.
///
/// - Parameter closure: The closure to run.
func around(_ closure: () throws -> Void) rethrows { try closure() }

/// Adds two points.
func + (lhs: Point, rhs: Point) -> Point { lhs }

/// Counts.
func tally() -> Int? { nil }

/// Keeps.
func keep(_ value: Int) {}

/// Loads.
func load() throws(Failure) {}
