def load(path, parse):
    try:
        return parse(path)
    except Exception:
        return None


def load_bare(path, parse):
    try:
        return parse(path)
    except:
        return {}


def load_unused_name(path, parse):
    try:
        return parse(path)
    except Exception as error:
        return False


def load_block_form(path, parse):
    try:
        return parse(path)
    except BaseException:

        return 0


def each(paths, parse, out):
    for path in paths:
        try:
            out.append(parse(path))
        except Exception:
            continue


def first(paths, parse):
    for path in paths:
        try:
            return parse(path)
        except BaseException:
            break
    return None


def bare_return(task):
    try:
        task()
    except Exception:
        return


def mixed_tuple(task):
    try:
        return task()
    except (KeyError, Exception):
        return None


def dotted_broad_type(task):
    try:
        return task()
    except builtins.Exception:
        return None


def second_handler_swallows(task):
    try:
        return task()
    except KeyError as missing:
        raise RuntimeError("missing") from missing
    except Exception:
        return None


def another_name_is_not_the_error(task, error):
    try:
        return task()
    except Exception as caught:
        return error


def named():
    try:
        work()
    except Exception as error:
        return None
