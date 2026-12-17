import os
import shutil
from io import BytesIO
from flask import Flask, request, send_file

app = Flask(__name__)


@app.route("/download")
def download():
    name = request.args.get("file")
    return send_file("/srv/files/" + name)


@app.route("/read")
def read():
    path = request.args["path"]
    with open(path) as handle:
        return handle.read()


def remove():
    shutil.rmtree(request.form["folder"])


@app.route("/other/<name>")
def other(name):
    if name not in ("a.txt", "b.txt"):
        print("unknown")
    return send_file(os.path.join("/srv/files", name))


@app.route("/param/<name>")
def param(name, allowed):
    if name in allowed:
        return send_file(os.path.join("/srv/files", name))
    return "missing", 404


@app.route("/request/<name>")
def from_request(name):
    names = request.args.getlist("allowed")
    if name in names:
        return send_file(os.path.join("/srv/files", name))
    return "missing", 404


def build_named(name):
    return os.path.join("/srv/files", name)


@app.route("/exported")
def export_named():
    table = request.args.get("table")
    output = build_named(table)
    return send_file(output, as_attachment=True)


@app.route("/maybe")
def export_maybe():
    table = request.args.get("table")
    output = BytesIO()
    if table:
        output = table
    return send_file(output, as_attachment=True)


FILES = {"a": "/srv/files/a.txt"}


@app.route("/lookup")
def lookup_file():
    key = request.args.get("key")
    picked = FILES.get(key, key)
    return send_file(picked)


@app.route("/lookup-param")
def lookup_param(table):
    key = request.args.get("key")
    picked = table[key]
    return send_file(picked)


def name_of(table):
    return table


@app.route("/echo")
def echo():
    table = request.args.get("table")
    return send_file(name_of(table))


from pathlib import Path
from fastapi import FastAPI, HTTPException
from fastapi.responses import FileResponse

api = FastAPI()
BASE = Path("/srv/files")


@api.get("/raw/{name}")
async def unguarded(name: str):
    return FileResponse(BASE.joinpath(name))


@api.get("/unresolved/{name}")
async def unresolved(name: str):
    target = BASE.joinpath(name)
    if not target.is_relative_to(BASE):
        raise HTTPException(400)
    return FileResponse(target)


@api.get("/after/{name}")
async def used_before_check(name: str):
    target = BASE.joinpath(name).resolve()
    response = FileResponse(target)
    if not target.is_relative_to(BASE.resolve()):
        raise HTTPException(400)
    return response


@api.get("/fall/{name}")
async def no_exit(name: str):
    target = BASE.joinpath(name).resolve()
    if not target.is_relative_to(BASE.resolve()):
        print("outside")
    return FileResponse(target)


@api.get("/text/{name}")
async def text_type(name: str, other: str):
    return FileResponse(BASE.joinpath(other))


from typing import Annotated
from violating_peer import Plain


@api.get("/plain/{name}")
async def plain(name: Plain):
    return FileResponse(BASE.joinpath(name))


@api.get("/annotated/{name}")
async def annotated_str(name: Annotated[str, "path"]):
    return FileResponse(BASE.joinpath(name))
