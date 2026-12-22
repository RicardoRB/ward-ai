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


@app.route("/signin")
def signin():
    user = request.args.get("user")
    logger.info(f"login failed for {user!r}")
    logger.info(f"login failed for {user!a:>12}")
    logger.warning("login failed for %r", user)
    logger.error("login failed for %a from %r", user, user)
    return "ok"


@app.route("/second")
def second():
    user = request.args.get("user")
    logger.log(logging.INFO, "user %r", user)
    logger.warning("user %r" % user)
    logger.warning("user %r on %s" % (user, "web"))
    return "ok"
