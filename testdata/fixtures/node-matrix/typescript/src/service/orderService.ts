import { findById, type Order, save } from "../repository/orderRepository.js";

/**
 * Places an order.
 *
 * @param id the order id
 * @param total the amount, which must be positive
 * @returns the stored order
 */
export function placeOrder(id: string, total: number): Order {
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
export function orderTotal(id: string): number {
  const order = findById(id);
  if (!order) {
    throw new Error(`unknown order ${id}`);
  }
  return order.total;
}
