func connect(config: Config, input: String) {
    sign(apiKey: input)
    sign(apiKey: "")
    sign(name: "abc123")
    config.signingKey = input
    config.signingKey = "\(input)"
}

// sign(apiKey: "abc123") in a comment
let note = "config.signingKey = \"abc123\""
