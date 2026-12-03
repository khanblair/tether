import unittest

from target import normalize


class NormalizeTests(unittest.TestCase):
    def test_trims_and_uppercases(self):
        self.assertEqual(normalize("  Hello  "), "HELLO")
