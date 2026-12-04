import unittest

from target import port


class PortTests(unittest.TestCase):
    def test_defaults_to_documented_port(self):
        self.assertEqual(port({}), 8080)
