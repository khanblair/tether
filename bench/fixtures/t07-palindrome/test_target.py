import unittest

from target import is_palindrome


class PalindromeTests(unittest.TestCase):
    def test_ignores_case_and_spaces(self):
        self.assertTrue(is_palindrome("Never odd or even"))
