import markupsafe
from markupsafe import Markup


def render(user, other):
    first = Markup(user)
    second = markupsafe.Markup(other)
    return first, second
