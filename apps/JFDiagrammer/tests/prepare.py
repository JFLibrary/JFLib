"""Before JFDiagrammer's scripts (build_rs.py, section "test-prepare"): build/jd15-ablage with the folder "unterordner" in
it, which file_save_as.uis and file_options.uis look for in the save dialog.  A folder of their own: build/ itself holds
whatever the other apps' scripts leave there, and the dialog shows only so many of them."""
from pathlib import Path

if __name__ == '__main__':
    (Path(__file__).resolve().parents[3]/'build/jd15-ablage/unterordner').mkdir(parents=True, exist_ok=True)
