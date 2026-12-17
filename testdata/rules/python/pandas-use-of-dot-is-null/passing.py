import pandas as pd

frame = pd.DataFrame()
missing = frame.isna()
other = pd.isna(frame)
name = frame.isnull
# frame.isnull()
_text = "frame.isnull()"
