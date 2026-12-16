import { orderTotal, placeOrder } from "../service/orderService.js";

/**
 * Places an order and describes it.
 *
 * @param id the order id
 * @param total the amount, which must be positive
 * @returns a line naming the placed order
 */
export function postOrder(id: string, total: number): string {
  return `placed ${placeOrder(id, total).id}`;
}

/**
 * Describes the total of an order.
 *
 * @param id the order id
 * @returns a line with the total
 */
export function getTotal(id: string): string {
  return `total ${String(orderTotal(id))}`;
}
