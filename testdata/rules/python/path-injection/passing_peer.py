from enum import Enum


class Color(str, Enum):
    red = "red.webp"


class Shade(Color):
    dark = "dark.webp"
