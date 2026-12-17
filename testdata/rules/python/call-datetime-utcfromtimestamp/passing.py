import datetime
from datetime import timezone

aware = datetime.datetime.fromtimestamp(0, timezone.utc)
reference = datetime.datetime.utcfromtimestamp
