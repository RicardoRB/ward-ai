let g = { x in 1 }
let skipped = { bad in print(1) }
let projected = { $bad in print(item.bad) }
let labelled = { `bad` in send(bad: 1) }
