let names = people.map(\.name)
let sizes = people.map { $0.name.count }
let loud = people.map { $0.name() }
let sum = values.map { $0 + 1 }
let text = "{ $0.name }"
// { $0.name }
let size = state.withLock { $0.size }
let raw = state.withLockUnchecked { $0.chunks }
func names(commandStack: [ParsableCommand.Type]) -> [String] {
    return commandStack.map { $0._commandName }
}
struct Help {
    init(types: [any Command.Type]) {
        self.names = types.map { $0.name }
    }
}
