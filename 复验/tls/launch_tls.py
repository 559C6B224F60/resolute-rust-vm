"""Legacy entry point for the TLS archive verifier."""
from pathlib import Path
import runpy

if __name__ == "__main__":
    runpy.run_path(str(Path(__file__).with_name("verify_ubuntu.py")), run_name="__main__")
