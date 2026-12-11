protocol Combined: Readable, Writable {}
func accept(_ value: Readable & Writable) {}
typealias Both = Readable & Writable
// protocol Combined: Readable & Writable {}
let text = "protocol Combined: Readable & Writable {}"
