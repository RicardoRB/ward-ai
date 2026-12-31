from fastapi import Depends, FastAPI

app = FastAPI()


@app.get("/items/{item_id}")
def read_item(item_id: int):
    return {}


@app.get("/orders/{order_id}")
def read_order(order=Depends(load)):
    return {}


@app.get("/things/{thing_id}")
def read_thing(**path):
    return {}


@app.get("/static")
def read_static():
    return {}


@helper.get("/items/{item_id}")
def not_a_route_without_fastapi_import_check():
    return {}


# @app.get("/items/{item_id}")
text = '@app.get("/items/{item_id}")'


from fastapi import Path

@app.get("/accounts/{account-id}")
def account(identifier: str = Path(alias="account-id")):
    return identifier
