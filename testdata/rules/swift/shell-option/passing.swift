func run(path: String) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/tar")
    process.arguments = ["-xf", path]
    try process.run()
    // process.arguments = ["-c", command]
    let note = "process.arguments = [\"-c\", command]"
}
