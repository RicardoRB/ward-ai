import datetime
from calendar import date

aware = datetime.datetime.fromtimestamp(0, datetime.timezone.utc).date()
other = date.fromtimestamp(1)
