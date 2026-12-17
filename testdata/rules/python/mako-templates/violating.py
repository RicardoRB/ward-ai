import mako.template
from mako.template import Template


def render(text):
    one = mako.template.Template(text)
    two = Template(text)
    return one, two
