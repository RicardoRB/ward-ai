class Config:
    def __init__(self):
        self.host = "localhost"
        self.port: int = 8080
        self.debug = False

    def address(self):
        return f"{self.host}:{self.port}"

    def describe(self):
        return str(getattr(self, "debug")) + self.host


import configparser

parser = configparser.ConfigParser()
parser.optionxform = str


class Level(int):
    def __new__(cls, value):
        obj = int.__new__(cls, value)
        obj._value_ = value
        return obj


from passing_peer import Labelled, Parsing, current, loaded


Parsing.optionxform_copy = str
Parsing().delimiter_copy = "="
current.session_copy = 1
loaded.session_copy = 1
Labelled.set_by_name_elsewhere = True


class Parser:
    def __init__(self):
        self._offsets = []
