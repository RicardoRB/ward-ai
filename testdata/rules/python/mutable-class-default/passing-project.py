from pydantic import BaseModel


class AppModel(BaseModel):
    pass


class Shared(AppModel):
    items: list[str] = []


class Deeper(Shared):
    other = {}
