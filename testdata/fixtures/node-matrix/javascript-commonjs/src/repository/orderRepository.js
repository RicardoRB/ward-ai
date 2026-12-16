"use strict";

const orders = new Map();

/**
 * Stores an order.
 *
 * @param {object} order the order to store
 */
function save(order) {
  orders.set(order.id, order);
}

/**
 * Finds an order by its id.
 *
 * @param {string} id the order id
 * @returns {{id: string, total: number} | undefined} the order, or nothing when the id is unknown
 */
function findById(id) {
  return orders.get(id);
}

module.exports = { findById, save };
