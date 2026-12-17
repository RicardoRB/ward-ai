"use strict";

const { findById, save } = require("../repository/orderRepository");

/**
 * Places an order.
 *
 * @param {string} id the order id
 * @param {number} total the amount, which must be positive
 * @returns {{id: string, total: number}} the stored order
 */
function placeOrder(id, total) {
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
function orderTotal(id) {
  const order = findById(id);
  if (!order) {
    throw new Error(`unknown order ${id}`);
  }
  return order.total;
}

module.exports = { orderTotal, placeOrder };
