def items(db=Depends(get_db)):
    return db
