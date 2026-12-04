import unittest

from target import unique


class UniqueTests(unittest.TestCase):
    def test_preserves_first_seen_order(self):
        self.assertEqual(unique([3, 1, 3, 2]), [3, 1, 2])
