import unittest

from target import slugify


class SlugifyTests(unittest.TestCase):
    def test_removes_punctuation_and_uses_hyphens(self):
        self.assertEqual(slugify("Hello, World!"), "hello-world")
