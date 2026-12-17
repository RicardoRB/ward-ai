/** An order placed by a customer, keyed by its id. */
interface Order {
  /** The id of the order. */
  readonly id: string;
  /** The amount of the order. */
  readonly total: number;
}

const orders = new Map<string, Order>();

/**
 * Stores an order.
 *
 * @param order the order to store
 */
function save(order: Order): void {
  orders.set(order.id, order);
}

/**
 * Finds an order by its id.
 *
 * @param id the order id
 * @returns the order, or nothing when the id is unknown
 */
function findById(id: string): Order | undefined {
  return orders.get(id);
}

export { findById, save };
export type { Order };
