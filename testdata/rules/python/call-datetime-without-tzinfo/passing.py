import datetime
from datetime import datetime as moment
from datetime import timezone

by_keyword = datetime.datetime(2020, 1, 1, tzinfo=timezone.utc)
by_position = moment(2020, 1, 1, 0, 0, 0, 0, timezone.utc)
converted = moment(2020, 1, 1).astimezone()
spread = moment(*parts)
