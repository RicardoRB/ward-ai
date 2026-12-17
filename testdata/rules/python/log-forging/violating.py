import logging

from flask import Flask, request

app = Flask(__name__)
logger = logging.getLogger(__name__)


@app.route("/login")
def login():
    user = request.args.get("user")
    logger.info("login attempt by " + user)
    logging.warning("failed login %s", user)
    return "ok"
