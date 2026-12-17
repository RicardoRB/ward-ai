import { type Order, orderTotal as totalOf, placeOrder as place } from "@repo/ui/order";

/**
 * Places an order through the UI package.
 *
 * @param id the order id
 * @param total the amount, which must be positive
 * @returns the stored order
 */
export function placeOrder(id: string, total: number): Order {
  return place(id, total);
}

/**
 * Reads the total of an order through the UI package.
 *
 * @param id the order id
 * @returns the total
 */
export function orderTotal(id: string): number {
  return totalOf(id);
}
