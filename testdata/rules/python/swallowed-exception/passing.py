import logging

logger = logging.getLogger(__name__)


def reads_the_error(task):
    try:
        return task()
    except Exception as error:
        return str(error)


def wraps_the_error(task, failure):
    try:
        return task()
    except Exception as error:
        return failure(error)


def formats_the_error(task):
    try:
        return task()
    except OSError as error:
        return f"failed: {error}"


def re_raises(task):
    try:
        return task()
    except Exception:
        raise


def logs_first(task):
    try:
        return task()
    except Exception:
        logger.exception("task failed")
        return None


def does_nothing_else_is_another_rule(task):
    try:
        task()
    except Exception:
        pass


def lookup_with_fallback(table, key):
    try:
        return table[key]
    except KeyError:
        return None


def item_with_fallback(items, index):
    try:
        return items[index]
    except IndexError:
        return None


def attribute_probe(value):
    try:
        return value.size
    except AttributeError:
        return 0


def end_of_iteration(iterator):
    try:
        return next(iterator)
    except StopIteration:
        return None


def optional_module():
    try:
        import fast_json
    except ImportError:
        return None
    return fast_json


def conversion(text):
    try:
        return int(text)
    except ValueError:
        return None


def dotted_expected_type(table, key):
    try:
        return table[key]
    except builtins.KeyError:
        return


def skips_missing(rows, out):
    for row in rows:
        try:
            out.append(row["id"])
        except KeyError:
            continue


def handler_does_more(task, out):
    try:
        return task()
    except Exception:
        out.append("failed")
        return None


def handler_returns_a_call_on_the_error(task, wrap):
    try:
        return task()
    except Exception as error:
        return wrap(error=error)


def the_same_characters_in_a_string():
    return "except Exception: return None"


# except Exception: return None
def the_same_characters_in_a_comment():
    return 1


def named_types_are_handled(path, parse, errors):
    try:
        return parse(path)
    except (OSError, RuntimeError):
        return []


def named_type_with_an_unused_name(path, parse):
    try:
        return parse(path)
    except OSError as error:
        return False


def called_type(task, errors):
    try:
        return task()
    except errors():
        return None


def domain_lookup(users, user_id):
    try:
        return users.get(pk=user_id)
    except users.model.DoesNotExist:
        return None


def lookup_or_empty(table, key):
    # a fallback for a named exception is the handling of that case, not a swallowed error
    try:
        return table[key]
    except KeyError: return []
