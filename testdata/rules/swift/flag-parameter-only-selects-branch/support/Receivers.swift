final class Phone: Device, Loggable {
    func use() {
        restart(hard: true)
        self.log(verbose: true)
    }

    override func sleep(deep: Bool) {
        super.sleep(deep: deep)
        super.wake(fast: true)
    }
}

let sharedHub: Hub = Hub()

func makeHub() -> Hub { Hub() }

final class Wiring {
    static let primary: Hub = makeHub()
    lazy var built: Hub = { Hub() }()

    func singletons() {
        Hub.shared.ping(loud: true)
        Hub.current.beat(loud: true)
        sharedHub.hum(loud: true)
        Phone.reset(all: true)
    }

    func factories() {
        makeHub().buzz(loud: true)
        Hub.make().click(loud: true)
        let made = Wiring.primary
        made.pop(loud: true)
    }

    func closures(hubs: [Hub], source: () -> Hub) {
        built.tap(loud: true)
        hubs.forEach { $0.knock(loud: true) }
        hubs.forEach { hub in hub.chime(loud: true) }
        source().ring(loud: true)
        let build = { Hub() }
        build().snap(loud: true)
        let play = Hub.shared.clap
        play(true)
        Phone().restart(hard: false)
    }
}
