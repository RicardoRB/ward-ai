enum Event {
    case moved(Int, Int, Int, Int, Int, Int)
    case sized(width: Int, height: Int, depth: Int, scale: Int, rotation: Int, mirror: Bool)
}
