func labels() {
    print("welcome")
    print("welcome")
    print("welcome")
    print("welcome")
}
func repeated() {
    log("use other")
    log("use other")
    log("use other")
    log("use other")
}

struct Options {
    @Option(help: "the input file") var first: String
    @Option(help: "the input file") var second: String
    @Option(help: "the input file") var third: String
    @Option(help: "the input file") var fourth: String
}
