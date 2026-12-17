import datetime
from datetime import datetime as moment
from datetime import timezone

zoned = datetime.datetime.strptime(text, "%Y-%m-%d %z")
replaced = moment.strptime(text, "%H:%M").replace(tzinfo=timezone.utc)
converted = moment.strptime(text, "%H:%M").astimezone()
dynamic = moment.strptime(text, pattern)
