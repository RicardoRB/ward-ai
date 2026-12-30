let g = { x in x + 1 }
func run() async {
    await withContinuation { continuation in
        onResponse {
            continuation.resume(returning: $0)
        }
    }
    stream.onResponse { response in
        initialResponse = response
    }
    items.forEach { _ in print("item") }
}
let isOffline: (Failure) -> Bool = { error in
    if let error = error.underlying {
        return error.isOffline
    }
    return false
}
let adapter = Adapter { request, _ in
    var request = request
    request.retries += 1
    return request
}
List($names) { $name in Text(name) }
List($names) { $name in TextField($name) }
let ignored = { `foo` in _ = foo }
let again = { foo in _ = `foo` }
let meta = { `class` in `class`.name }
let typed = { (count: Int) in count + 1 }
let owned = { [unowned self] value in self.use(value) }
let text = { name in "hello \(name)" }
let outer = { item in run { item.send() } }
