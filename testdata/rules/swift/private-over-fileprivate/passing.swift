extension String {
  fileprivate func Something(){}
}
class MyClass {
  fileprivate let myInt = 4
}
struct Outer {
  struct Inter {
    fileprivate struct Inner {}
  }
}
class MyClass2 {
  fileprivate(set) var myInt = 4
}
// fileprivate class MyClass {
let ward1032_0 = "fileprivate class MyClass {"
/*
fileprivate class MyClass {
  fileprivate(set) var myInt = 4
}
fileprivate actor MyActor {
  fileprivate let myInt = 4
}
fileprivate func f() {}
fileprivate var x = 0
*/
let ward1032Block = """
fileprivate class MyClass {
  fileprivate(set) var myInt = 4
}
fileprivate actor MyActor {
  fileprivate let myInt = 4
}
fileprivate func f() {}
fileprivate var x = 0
"""
nonisolated private final class Cache {}
