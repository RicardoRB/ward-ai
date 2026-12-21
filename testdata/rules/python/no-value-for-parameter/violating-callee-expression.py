import typer

app = typer.Typer or build_default()


@app.command()
def hello(who):
    print(who)


hello()
