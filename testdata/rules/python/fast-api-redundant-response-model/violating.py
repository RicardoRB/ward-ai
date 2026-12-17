from fastapi import FastAPI

app = FastAPI()


@app.get("/items", response_model=list[Item])
def read_items() -> list[Item]:
    return []


@app.post("/items", status_code=201, response_model=Item)
async def create_item(item: Item) -> Item:
    return item
