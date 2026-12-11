func load(data: Data) throws {
    let a = try NSKeyedUnarchiver.unarchivedObject(ofClass: Profile.self, from: data)
    let c = try NSKeyedUnarchiver(forReadingFrom: data)
    // let b = NSKeyedUnarchiver.unarchiveObject(with: data)
    let note = "NSKeyedUnarchiver.unarchiveObject(with: data)"
}
