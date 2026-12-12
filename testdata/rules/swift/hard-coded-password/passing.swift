func connect(config: Config, input: String) {
    open(host: "db", password: input)
    open(host: "db", password: "")
    open(host: "db", user: "admin")
    config.password = input
    config.password = "\(input)"
}

// open(password: "hunter2") in a comment
let note = "config.password = \"hunter2\""
