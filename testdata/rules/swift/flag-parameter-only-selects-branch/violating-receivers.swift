import Foundation

// only support/Receivers.swift calls these, through receivers that need more than a written type
final class Hub {
    static let shared = Hub()
    static var current: Hub { Hub() }

    static func make() -> Hub { Hub() }

    func ping(loud: Bool) {
        if loud { print("p") }
    }

    func beat(loud: Bool) {
        if loud { print("b") }
    }

    func hum(loud: Bool) {
        if loud { print("h") }
    }

    func buzz(loud: Bool) {
        if loud { print("z") }
    }

    func click(loud: Bool) {
        if loud { print("c") }
    }

    func pop(loud: Bool) {
        if loud { print("o") }
    }

    func tap(loud: Bool) {
        if loud { print("t") }
    }

    func knock(loud: Bool) {
        if loud { print("k") }
    }

    func chime(loud: Bool) {
        if loud { print("m") }
    }

    func ring(loud: Bool) {
        if loud { print("r") }
    }

    func snap(loud: Bool) {
        if loud { print("s") }
    }

    func clap(loud: Bool) {
        if loud { print("a") }
    }
}

class Device {
    func restart(hard: Bool) {
        if hard { print("x") }
    }

    func sleep(deep: Bool) {
        if deep { print("y") }
    }

    class func reset(all: Bool) {
        if all { print("w") }
    }

    func wake(fast: Bool) {
        if fast { print("v") }
    }
}

protocol Loggable {}

extension Loggable {
    func log(verbose: Bool) {
        if verbose { print("l") }
    }
}
