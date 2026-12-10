const express = require('express');

// A server file names a server framework, so a mention of document does not hide the finding.
exports.isServer = typeof document === 'undefined';

exports.handler = function (req) {
  return fetch(req.query.url);
};
