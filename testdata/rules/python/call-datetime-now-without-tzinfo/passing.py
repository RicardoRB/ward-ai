import datetime
from datetime import datetime as moment
from datetime import timezone

by_position = datetime.datetime.now(timezone.utc)
by_keyword = moment.now(tz=timezone.utc)
converted = moment.now().astimezone()
spread = moment.now(**options)
