import datetime
from datetime import date

aware = datetime.datetime.now(datetime.timezone.utc)
other = date.today
third = datetime.datetime.today
