try:
    load()
except ValueError:
    raise

try:
    run()
except ValueError:
    log()
except KeyError:
    raise

try:
    run()
except Exception:
    raise
except KeyboardInterrupt:
    log()

try:
    run()
except KeyboardInterrupt:
    raise
except ValueError:
    log()

try:
    run()
except (KeyError, TypeError):
    raise
except ValueError:
    log()

try:
    run()
except KeyboardInterrupt:
    raise
except Exception:
    log()


class Missing(Exception):
    pass


class Unrelated(Exception):
    pass


class Sibling(Missing):
    pass


try:
    run()
except Sibling:
    raise
except Unrelated:
    log()

try:
    run()
except decimal.FloatOperation:
    raise
except ValueError:
    log()

try:
    run()
except json.JSONDecodeError:
    raise
except KeyError:
    log()
