func parse() throws -> Int {
    try load()
    return 1
}
func plain() -> Int { 1 }
// func parse() throws -> Int {
let ward1032_0 = "func parse() throws -> Int {"
/*
func parse() throws -> Int {
    return 1
}
*/
let ward1032Block = """
func parse() throws -> Int {
    return 1
}
"""
