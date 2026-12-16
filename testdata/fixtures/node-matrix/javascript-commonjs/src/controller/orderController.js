"use strict";

const { orderTotal, placeOrder } = require("../service/orderService");

/**
 * Places an order and describes it.
 *
 * @param {string} id the order id
 * @param {number} total the amount, which must be positive
 * @returns {string} a line naming the placed order
 */
function postOrder(id, total) {
  return `placed ${placeOrder(id, total).id}`;
}

/**
 * Describes the total of an order.
 *
 * @param {string} id the order id
 * @returns {string} a line with the total
 */
function getTotal(id) {
  return `total ${orderTotal(id)}`;
}

module.exports = { getTotal, postOrder };
