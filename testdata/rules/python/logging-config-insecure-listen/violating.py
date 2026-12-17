import logging.config
from logging.config import listen


def serve():
    logging.config.listen(9999)
    listen(9998)
