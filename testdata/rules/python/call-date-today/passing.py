import datetime
from calendar import date

aware = datetime.datetime.now(datetime.timezone.utc).date()
other = date.today()


class Planner:
    def today(self):
        return 1


third = Planner().today()
