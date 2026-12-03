import unittest

from target import celsius_to_fahrenheit


class TemperatureTests(unittest.TestCase):
    def test_converts_celsius(self):
        self.assertEqual(celsius_to_fahrenheit(10), 50)
