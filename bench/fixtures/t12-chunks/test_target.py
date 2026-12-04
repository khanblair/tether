import unittest

from target import chunks


class ChunkTests(unittest.TestCase):
    def test_splits_consecutive_chunks(self):
        self.assertEqual(chunks([1, 2, 3, 4], 2), [[1, 2], [3, 4]])
