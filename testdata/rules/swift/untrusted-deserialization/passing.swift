func load(data: Data) throws {
    let a = try NSKeyedUnarchiver.unarchivedObject(ofClass: Profile.self, from: data)
    let c = try NSKeyedUnarchiver(forReadingFrom: data)
    // let b = NSKeyedUnarchiver.unarchiveObject(with: data)
    let note = "NSKeyedUnarchiver.unarchiveObject(with: data)"
}

func restricted(data: Data, store: Store) throws {
    let reader = NSKeyedUnarchiver(forReadingWith: data)
    reader.requiresSecureCoding = true
    let profile = reader.decodeObject(of: Profile.self, forKey: "root")
    let names = reader.decodeObject(of: [NSArray.self, NSString.self], forKey: "names")
    let count = reader.decodeInteger(forKey: "count")
    reader.finishDecoding()
    let cached = store.unarchiveObject(data)
}
