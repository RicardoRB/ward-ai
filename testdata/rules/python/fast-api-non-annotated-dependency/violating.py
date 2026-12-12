from fastapi import Depends, FastAPI, Query

app = FastAPI()


@app.get("/items")
def items(db=Depends(get_db), limit: int = Query(10)):
    return db, limit
