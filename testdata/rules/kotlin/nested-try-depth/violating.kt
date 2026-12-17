package fixture

fun guarded() {
    try {
        try {
            try {
                run()
            } finally {
                stop()
            }
        } finally {
            stop()
        }
    } finally {
        stop()
    }
}
