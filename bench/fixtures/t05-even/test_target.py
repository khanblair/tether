import unittest

from target import is_even


class EvenTests(unittest.TestCase):
    def test_checks_divisibility_by_two(self):
        self.assertTrue(is_even(4))
        self.assertFalse(is_even(5))
