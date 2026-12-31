let names = people.map { $0.name }
let ages = people.map { $0.age }
func titles(commands: [Command]) -> [String] {
    return commands.map { $0.title }
}
struct Registry {
    var kinds: [Command.Type] = []
    var titles: [String] { commands.map { $0.title } }
}
let names = users.map { $0.name }
