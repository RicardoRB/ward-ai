import json
import logging

from flask import Flask, request

app = Flask(__name__)
logger = logging.getLogger(__name__)


@app.route("/login")
def login():
    user = request.args.get("user")
    logger.info("login attempt by %r", repr(user))
    logging.warning("failed login %s", json.dumps(user))
    logger.info("login attempt")
    return "ok"


# logger.info("login attempt by " + request.args["u"])
NOTE = "logger.info('login attempt by ' + request.args['u'])"
