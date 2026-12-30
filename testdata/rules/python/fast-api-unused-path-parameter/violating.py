from fastapi import FastAPI

app = FastAPI()


@app.get("/items/{item_id}")
def read_item():
    return {}


@app.post("/users/{user_id}/posts/{post_id:path}")
async def write(user_id: int):
    return {}


@app.get("/teams/{team-id}")
def team(identifier: str = Path(alias="other-id")):
    return identifier


from pathlib import Path as Folder


@app.get("/files/{file-id}")
def files(identifier: str = Folder(alias="file-id")):
    return identifier


@app.get("/notes/{note_id}")
def note(identifier: str = Path(description='use alias="note_id"')):
    return identifier
