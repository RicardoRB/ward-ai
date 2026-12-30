let g = { x in 1 }
let skipped = { bad in print(1) }
let projected = { $bad in print(item.bad) }
let labelled = { `bad` in send(bad: 1) }

func nestedSameName() {
    run { $item in use(other.item); inner { item in use(item) } }
}
