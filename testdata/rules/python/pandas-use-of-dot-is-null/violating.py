import pandas as pd

frame = pd.DataFrame()
missing = frame.isnull()
other = pd.isnull(frame)
