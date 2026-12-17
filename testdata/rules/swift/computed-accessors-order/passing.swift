struct Box {
    var size: Int {
        get { 1 }
        set { print(newValue) }
    }
}
// var size: Int {
let ward1032_0 = "var size: Int {"
/*
struct Box {
    var size: Int {
        set { print(newValue) }
        get { 1 }
    }
}
*/
let ward1032Block = """
struct Box {
    var size: Int {
        set { print(newValue) }
        get { 1 }
    }
}
"""
