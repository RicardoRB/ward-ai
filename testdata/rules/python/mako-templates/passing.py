from mako.lookup import TemplateLookup
from jinja2 import Template as JinjaTemplate


def render(text, lookup):
    note = "mako.template.Template(text)"
    # mako.template.Template(text)
    return TemplateLookup(directories=["."]).get_template(text), JinjaTemplate(text), note, lookup


class Template:
    def __init__(self, text):
        self.text = text


def other(text):
    return Template(text)
