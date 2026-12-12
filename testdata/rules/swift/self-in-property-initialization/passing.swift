class Holder {
    lazy var y = self.z
    var w: Int { self.z }
}
// var y = self.z
let ward1032_0 = "var y = self.z"
class Computed {
    var a: Int {
        let b = self.z
        return b
    }
    var c: Int {
        guard let d = self.e else { return 0 }
        return d
    }
}
