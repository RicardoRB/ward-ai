import xml.dom.pulldom
from defusedxml import ElementTree


def read(path, text):
    safe = ElementTree.parse(path)
    note = "xml.dom.pulldom.parse(path)"
    # xml.dom.pulldom.parse(path)
    return safe, note


def parse(path):
    return path


def other(path):
    return parse(path)


class Holder:
    def parse(self, path):
        return path

    def go(self, path):
        return self.parse(path)
