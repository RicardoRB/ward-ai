from flask import Flask
from flask_cors import CORS
from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware

app = Flask(__name__)
CORS(app, origins="https://app.example.com")
api = FastAPI()
api.add_middleware(CORSMiddleware, allow_origins=["https://app.example.com"])
CORS_ALLOW_ALL_ORIGINS = False


@app.after_request
def narrow(response):
    response.headers["Access-Control-Allow-Origin"] = "https://app.example.com"
    return response


# CORS(app, origins="*")
NOTE = 'CORS(app, origins="*")'
