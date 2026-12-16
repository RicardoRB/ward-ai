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
 * Places an order.
 *
 * @param id the order id
 * @param total the amount, which must be positive
 * @returns the stored order
 */
function placeOrder(id: string, total: number): Order {
  if (total <= 0) {
    throw new Error("total must be positive");
  }
  const order = { id, total };
  save(order);
  return order;
}

/**
 * Reads the total of an order.
 *
 * @param id the order id
 * @returns the total
 */
function orderTotal(id: string): number {
  const order = orders.get(id);
  if (!order) {
    throw new Error(`unknown order ${id}`);
  }
  return order.total;
}

export { orderTotal, placeOrder, save };
export type { Order };
