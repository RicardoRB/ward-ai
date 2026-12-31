/**
 * Adds two numbers.
 * - Parameter a: first number.
 * - Parameter b: second number.
 * - Returns: the sum.
 */
func add(a: Int, b: Int) -> Int { a + b }

/// Converts the value.
///
/// - Parameters:
///   - value: The value to convert
///   - clamped: Whether the result stays in the range
/// - Returns: The converted value.
/// - Throws: An error for a value that is not finite.
func convert(value: Double, clamped: Bool) throws -> Double { value }

// MARK: Not documented

func undocumented(count: Int) throws -> Int { count }

/// Scales the value.
///
/// - parameter value: The value to scale
/// - returns: The scaled value.
func scale(value: Double) -> Double { value }

/// Maps the value with a transform that may throw.
///
/// - Parameter transform: The transform to apply.
func mapValue(_ transform: (Int) throws -> Int) {}

extension Point {
    /// Compares two points.
    ///
    /// - Returns: Whether both points are equal.
    static func == (lhs: Point, rhs: Point) -> Bool { true }

    /// Orders two points.
    static func < (lhs: Point, rhs: Point) { }
}

/// Writes a line.
///
/// - Parameter line: The text.
func write(line: String) -> Void {}

/// Clears.
func clear() -> () {}

/// Stops.
func stop() -> Never { fatalError() }

/// Halts.
func halt() -> Swift.Never { fatalError() }

/// Ignores.
func sink(_: Int) {}

/// Runs.
func run() throws(Never) {}
