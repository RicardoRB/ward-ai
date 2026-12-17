import datetime
from datetime import datetime as moment
from datetime import timezone

by_position = datetime.datetime.fromtimestamp(0, timezone.utc)
by_keyword = moment.fromtimestamp(5, tz=timezone.utc)
converted = moment.fromtimestamp(5).astimezone()
spread = moment.fromtimestamp(*arguments)
