import unittest

from target import fibonacci


class FibonacciTests(unittest.TestCase):
    def test_starts_at_zero_and_one(self):
        self.assertEqual(fibonacci(0), 0)
        self.assertEqual(fibonacci(1), 1)
        self.assertEqual(fibonacci(5), 5)
