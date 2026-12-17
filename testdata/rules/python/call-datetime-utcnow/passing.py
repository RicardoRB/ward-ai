import datetime
from datetime import timezone

aware = datetime.datetime.now(timezone.utc)
reference = datetime.datetime.utcnow
