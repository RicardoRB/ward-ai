func load(data: Data) throws {
    let a = NSKeyedUnarchiver.unarchiveObject(with: data)
    let b = NSKeyedUnarchiver.unarchiveObject(withFile: "state")
    let c = try NSKeyedUnarchiver(forReadingWith: data)
}
