/**
 * A cache of orders.
 *
 * @param <K> the key type
 * @author the order team
 * @version 2
 * @since 1.4
 */
class Passing<K> {
  // @return the cache
  String note = "@throws IllegalStateException";

  /**
   * Looks an order up.
   *
   * @param key the key
   * @return the order
   * @throws IllegalStateException when the cache is closed
   */
  Object find(K key) {
    return key;
  }
}
