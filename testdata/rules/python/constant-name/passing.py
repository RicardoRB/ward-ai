from fastapi import FastAPI

MAX_SIZE = 10
app = FastAPI()
urlpatterns = [app]
store = {}
greeting = f"hi {MAX_SIZE}"
api = Blueprint("api", __name__, url_prefix="/api/v1")


revision = "3c9a1f"
down_revision = None
branch_labels = None
depends_on = None


def upgrade() -> None:
    pass


def downgrade() -> None:
    pass
