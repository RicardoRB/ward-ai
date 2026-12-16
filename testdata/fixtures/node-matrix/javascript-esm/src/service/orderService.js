import { findById, save } from "../repository/orderRepository.js";

/**
 * Places an order.
 *
 * @param {string} id the order id
 * @param {number} total the amount, which must be positive
 * @returns {{id: string, total: number}} the stored order
 */
export function placeOrder(id, total) {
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
 * @param {string} id the order id
 * @returns {number} the total
 */
export function orderTotal(id) {
  const order = findById(id);
  if (!order) {
    throw new Error(`unknown order ${id}`);
  }
  return order.total;
}
