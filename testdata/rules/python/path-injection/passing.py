import csv
import os
from io import BytesIO, StringIO
from flask import Flask, request, send_file
from werkzeug.utils import secure_filename

app = Flask(__name__)


@app.route("/download")
def download():
    name = secure_filename(request.args.get("file"))
    return send_file(os.path.join("/srv/files", name))


@app.route("/read")
def read():
    name = os.path.basename(request.args["path"])
    with open("/srv/files/" + name) as handle:
        return handle.read()


def fixed():
    with open("/etc/hostname") as handle:
        return handle.read()


ALLOWED = ("a.txt", "b.txt")


@app.route("/known/<name>")
def known(name):
    if name in ALLOWED:
        return send_file(os.path.join("/srv/files", name))
    return "missing", 404


@app.route("/checked/<name>")
def checked(name):
    if name not in ALLOWED:
        raise ValueError(name)
    with open("/srv/files/" + name) as handle:
        return handle.read()


@app.route("/listed/<name>")
def listed(name):
    names = [entry for entry in os.listdir("/srv/files") if entry.endswith(".txt")]
    if name in names:
        return send_file(os.path.join("/srv/files", name))
    return "missing", 404


@app.route("/inline/<name>")
def inline(name):
    if name in {"a.txt", "b.txt"}:
        return send_file(os.path.join("/srv/files", name))
    return "missing", 404


def dump_users(admin=False):
    output = BytesIO()
    output.write(b"id\n")
    output.seek(0)
    return output


DUMPERS = {"users": dump_users, "admins": lambda: dump_users(True)}


def build_table(tablename):
    model = lookup_model(tablename)
    temp = StringIO()
    writer = csv.writer(temp)
    writer.writerow(model.columns)
    output = BytesIO()
    output.write(temp.getvalue().encode("utf-8"))
    output.seek(0)
    return output


def dump_named(name):
    dump_func = DUMPERS.get(name)
    if dump_func:
        return dump_func()
    elif lookup_model(name):
        return build_table(tablename=name)
    else:
        raise KeyError


@app.route("/export")
def export_table():
    table = request.args.get("table")
    output = dump_named(table)
    return send_file(output, as_attachment=True)


@app.route("/buffer")
def export_buffer():
    table = request.args.get("table")
    output = BytesIO(table.encode("utf-8"))
    return send_file(output, as_attachment=True)


def build_report(name):
    output = StringIO()
    csv.writer(output).writerow([name])
    return output


@app.route("/report")
def report():
    table = request.args.get("table")
    return send_file(build_report(table), as_attachment=True)


from enum import Enum
from pathlib import Path
from typing import Optional
from uuid import UUID
from fastapi import FastAPI, HTTPException
from fastapi.responses import FileResponse

api = FastAPI()
BASE = Path("/srv/files")


class Size(str, Enum):
    small = "small.webp"
    large = "large.webp"


class Kind(Size):
    huge = "huge.webp"


@api.get("/thumbs/{item_id}/{size}")
async def thumb(item_id: UUID, size: Size):
    return FileResponse(BASE.joinpath(str(item_id), size.value))


@api.get("/kinds/{number}/{kind}")
async def kinds(number: int, kind: Optional[Kind] = None):
    return FileResponse(BASE.joinpath(str(number), kind.value))


@api.get("/docs/{name}")
async def guarded(name: str):
    target = BASE.joinpath(name).resolve()
    if not target.is_relative_to(BASE.resolve()):
        raise HTTPException(400)
    return FileResponse(target)


@api.get("/inside/{name}")
async def inside(name: str):
    target = (BASE / name).resolve()
    if target.is_relative_to(BASE.resolve()):
        return FileResponse(target)
    raise HTTPException(400)


@api.get("/real/{name}")
async def real(name: str):
    target = os.path.realpath(os.path.join("/srv/files", name))
    if os.path.commonpath([target, "/srv/files"]) != "/srv/files":
        raise HTTPException(400)
    return FileResponse(target)


from typing import Annotated
from fastapi import Path as PathParam
import passing_peer
from passing_peer import Color, Shade


@api.get("/imported/{color}/{shade}")
async def imported(color: Color, shade: Annotated[Shade, PathParam(title="shade")]):
    return FileResponse(BASE.joinpath(color.value, shade.value))


@api.get("/module/{color}")
async def through_module(color: passing_peer.Color):
    return FileResponse(BASE.joinpath(color.value))


@api.get("/annotated/{item_id}")
async def annotated(item_id: Annotated[UUID, PathParam(title="id")]):
    return FileResponse(BASE.joinpath(str(item_id)))


import re
from flask import abort

TASKS = Path("/srv/tasks")
SLUG = re.compile(r"[a-z0-9_-]{1,64}")


def inside_by_relative_to(base, name):
    target = (base / name).resolve()
    try:
        target.relative_to(base)
    except ValueError:
        raise
    return target


def inside_by_parents(base, name):
    target = (base / name).resolve()
    if base not in target.parents:
        raise ValueError("outside")
    return target


def inside_by_prefix(base, name):
    target = os.path.realpath(os.path.join(base, name))
    if not target.startswith(str(base) + os.sep):
        raise ValueError("outside")
    return target


@app.route("/tasks/<task_id>")
def task_by_full_match():
    task_id = request.args.get("id")
    if not re.fullmatch(r"[a-z0-9-]{1,64}", task_id):
        abort(400)
    return open(TASKS / task_id)


@app.route("/tasks/compiled")
def task_by_compiled_pattern():
    task_id = request.args.get("id")
    if not SLUG.fullmatch(task_id):
        abort(400)
    return open(TASKS / task_id)


@app.route("/tasks/digits")
def task_by_digits():
    task_id = request.args.get("id")
    if re.fullmatch(r"\d+", task_id):
        return open(TASKS / task_id)
    return "missing", 404


@app.route("/tasks/joined/<name>")
def task_by_helper():
    name = request.args.get("name")
    return open(inside_by_relative_to(TASKS, name))


@app.route("/tasks/parents")
def task_by_parents_helper():
    name = request.args.get("name")
    return open(inside_by_parents(TASKS, name))


@app.route("/tasks/prefix")
def task_by_prefix_helper():
    name = request.args.get("name")
    return open(inside_by_prefix(TASKS, name))
