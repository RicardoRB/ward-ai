import pandas as pd

frame = pd.DataFrame()
present = frame.notnull()
other = pd.notnull(frame)
