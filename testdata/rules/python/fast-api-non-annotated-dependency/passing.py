from typing import Annotated

from fastapi import Depends, FastAPI, Query

app = FastAPI()


@app.get("/items")
def items(db: Annotated[object, Depends(get_db)], limit: Annotated[int, Query()] = 10):
    return db, limit


def plain(value=make()):
    return value


# def items(db=Depends(get_db)): pass
TEXT = "def items(db=Depends(get_db)): pass"
