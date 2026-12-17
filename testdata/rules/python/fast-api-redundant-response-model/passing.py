from fastapi import FastAPI

app = FastAPI()


@app.get("/items", response_model=list[Item])
def read_items() -> Response:
    return Response()


@app.get("/other", response_model=Item)
def read_other():
    return {}


@app.get("/plain")
def read_plain() -> Item:
    return Item()


@app.get("/none", response_model=None)
def read_none() -> None:
    return None


# @app.get("/items", response_model=Item)
text = '@app.get("/items", response_model=Item)'
