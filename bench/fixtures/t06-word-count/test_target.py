import unittest

from target import word_count


class WordCountTests(unittest.TestCase):
    def test_counts_words(self):
        self.assertEqual(word_count("two words"), 2)
