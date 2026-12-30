from enum import Enum


class Shade(str, Enum):
    DARK = "dark"

    def darken(self):
        return self


print(Shade.DARK.darken())
