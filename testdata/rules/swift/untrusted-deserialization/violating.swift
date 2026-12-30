func load(data: Data) throws {
    let a = NSKeyedUnarchiver.unarchiveObject(with: data)
    let b = NSKeyedUnarchiver.unarchiveObject(withFile: "state")
    let c = try NSKeyedUnarchiver(forReadingWith: data)
}

func unrestricted(data: Data, flag: Bool, classes: [AnyClass]) {
    let a = NSKeyedUnarchiver(forReadingWith: data)
    a.requiresSecureCoding = true
    _ = a.decodeObject(forKey: "root")
    let b = NSKeyedUnarchiver(forReadingWith: data)
    b.requiresSecureCoding = true
    _ = b.decodeObject(of: NSObject.self, forKey: "root")
    let c = NSKeyedUnarchiver(forReadingWith: data)
    _ = c.decodeObject(of: Profile.self, forKey: "root")
    c.requiresSecureCoding = true
    let d = NSKeyedUnarchiver(forReadingWith: data)
    if flag { d.requiresSecureCoding = true }
    let e = NSKeyedUnarchiver(forReadingWith: data)
    e.requiresSecureCoding = true
    hand(e)
    let f = NSKeyedUnarchiver(forReadingWith: data)
    f.requiresSecureCoding = true
    f.requiresSecureCoding = false
    let g = NSKeyedUnarchiver.unarchiveObject
    let h = try? NSKeyedUnarchiver.unarchiveTopLevelObjectWithData(data)
    let i = MyUnarchiver.unarchiveObject(with: data)
}

func qualifiedRoot(data: Data) {
    let e = NSKeyedUnarchiver(forReadingWith: data)
    e.requiresSecureCoding = true
    _ = e.decodeObject(of: Foundation.NSObject.self, forKey: "root")
}
