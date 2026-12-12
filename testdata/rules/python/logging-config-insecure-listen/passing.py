import logging.config


def serve(server):
    logging.config.dictConfig({"version": 1})
    note = "logging.config.listen(9999)"
    # logging.config.listen(9999)
    server.listen(9999)
    return note


def listen(port):
    return port


def other():
    return listen(1)
