import unittest

from target import add


class AddTests(unittest.TestCase):
    def test_adds_integers(self):
        self.assertEqual(add(2, 3), 5)
