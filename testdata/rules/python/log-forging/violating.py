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


@app.route("/signin")
def signin():
    user = request.args.get("user")
    logger.info(f"login failed for {user}")  # <-
    logger.info(f"login failed for {user!s}")  # <-
    logger.info("login failed for %s and %r", user, "constant")  # <-
    logger.info("seen %r from %s", "constant", user)  # <-
    logger.info("login failed for %(who)s", {"who": user})  # <-
    return "ok"


@app.route("/second")
def second():
    user = request.args.get("user")
    logger.log(logging.INFO, "user %s", user)
    logger.warning("user %s" % user)
    logger.warning("user %s on %r" % (user, "web"))
    return "ok"
