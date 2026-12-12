from fastapi import FastAPI

app = FastAPI()


@app.get("/items/{item_id}")
def read_item():
    return {}


@app.post("/users/{user_id}/posts/{post_id:path}")
async def write(user_id: int):
    return {}
