import pathlib
import runpy
import unittest
from unittest.mock import patch


class SerialProbeTest(unittest.TestCase):
    @patch("socket.create_connection")
    def test_login_prompt_ends_probe_without_sending_input(self, connect):
        stream = connect.return_value
        stream.recv.side_effect = [b"Debian login:", b""]
        probe = pathlib.Path(__file__).parents[1] / "guest" / "verify_serial.py"
        runpy.run_path(str(probe), run_name="__main__")
        stream.sendall.assert_not_called()
        stream.close.assert_called_once()
