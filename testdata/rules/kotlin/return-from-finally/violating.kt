package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        return 2
    }
}

fun named(items: List<Int>) {
    try {
        work()
    } finally {
        items.forEach {
            if (it == 0) return@named
            if (it == 1) return
        }
    }
}

fun outer(items: List<Int>) {
    items.forEach {
        try {
            work()
        } finally {
            return@forEach
        }
    }
}
