import logging

logger = logging.getLogger(__name__)

logger.error("not in a handler")
try:
    run()
except ValueError:
    logger.exception("failed")
except KeyError:
    logger.error("missing", exc_info=True)
except OSError:
    logger.warning("os problem")
except TypeError:
    print("logger.error('x')")
# logger.error("inside a comment")
TEXT = "logger.error('x')"
