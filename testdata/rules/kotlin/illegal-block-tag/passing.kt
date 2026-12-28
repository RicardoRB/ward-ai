package fixture

/**
 * Loads a thing.
 *
 * @param key the key
 * @return the thing
 * @throws IllegalStateException when the thing is missing
 * @see load
 * @since 1.0
 */
fun load(key: String): String = key

val text = "@version 2"
// @version 2

fun routes(router: Router) {
    /**
     * Lists the things.
     *
     * @response 200 the things
     * @path id the thing
     */
    router.list("things") {
        /**
         * @response 404 no thing
         */
        router.fail()
    }

    /** @response 200 */
    if (router.ready()) {
        router.start()
    }
}
