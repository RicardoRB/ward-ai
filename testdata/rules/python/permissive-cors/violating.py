from flask import Flask
from flask_cors import CORS
from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware

app = Flask(__name__)
CORS(app, origins="*")
api = FastAPI()
api.add_middleware(CORSMiddleware, allow_origins=["*"], allow_credentials=False)
CORS_ALLOW_ALL_ORIGINS = True


@app.after_request
def open_up(response):
    response.headers["Access-Control-Allow-Origin"] = "*"
    return response
