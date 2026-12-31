"""Contrôle du champ NGH dans le P1 logique, sans ROM ni BIOS."""
import unittest
from packneo import game_id


class Identifier(unittest.TestCase):
    def test_from_program(self):
        for value in (0, 0x729, 0x684f, 65535):
            raw = bytes(256) + b'NEO-GEO\0' + value.to_bytes(2, 'big')
            self.assertEqual(game_id(raw), value)
            self.assertEqual(game_id(raw, value), value)
            for bad in (-1, 65536, value ^ 1, True):
                with self.assertRaises(ValueError):
                    game_id(raw, bad)

    def test_invalid(self):
        for raw in (bytes(512), bytes(256) + b'NEO-GEO\0\1'):
            with self.assertRaises(ValueError):
                game_id(raw)
