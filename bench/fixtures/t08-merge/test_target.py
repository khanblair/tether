import unittest

from target import merge


class MergeTests(unittest.TestCase):
    def test_returns_sorted_values(self):
        self.assertEqual(merge([1, 4], [2, 3]), [1, 2, 3, 4])
