"""Tests avec signaux synthétiques. Pas de ressource externe."""
import struct
import unittest

from ir68_audio import arrange, encode_pcm, effect_bank, fm
from ir68_audio.percussion import delta_b


def data(*events):
    return b"".join(struct.pack("<BBH", *e) for e in events)


class Conversion(unittest.TestCase):
    def test_effect_bank(self):
        source = bytearray([85]) * 4096
        m1, v1 = effect_bank(source, [bytes(512)] + [bytes(256)] * 28)
        self.assertEqual(len(v1), 30 * 256)
        self.assertEqual(struct.unpack_from('<HH', m1, 0x740), (0, 1))
        self.assertEqual(struct.unpack_from('<HH', m1, 0x740 + 28 * 4), (29, 29))
        self.assertEqual(m1[0x7b4:], source[0x7b4:])
        self.assertEqual(source, bytes([85]) * 4096)
        m1, v1 = effect_bank(b'', [bytes(0x80000)])
        self.assertEqual(m1[0x740:0x744], b'\x00\x00\xff\x07')
        self.assertEqual(len(m1), 0x800)

    def test_bad_effects(self):
        for blocks in ([b''], [bytes(255)], [bytes(256)] * 30, [bytes(0x80100)]):
            with self.assertRaises(ValueError):
                effect_bank(b'', blocks)

    def test_format(self):
        for buf in (b"", b"123", bytes(4)):
            with self.assertRaises(ValueError):
                fm(buf)

    def test_timer(self):
        a = data((1, 0, 700))
        b = data(*[(1, 0, 1)] * 700)
        self.assertEqual(fm(a), fm(b))
        self.assertEqual(fm(a)[1]['ticks'], 120)

    def test_channel(self):
        source = data((160, 127, 0), (176, 38, 13), (176, 6, 8))
        _, report = fm(source, order=[0])
        self.assertEqual(report["attaques"][0], 1)
        with self.assertRaises(ValueError):
            fm(source, order=[0, 0])

    def test_delta(self):
        for length, expected in [(0, 0), (1, 256), (512, 256), (513, 512)]:
            self.assertEqual(len(delta_b([0] * length)), expected)
        self.assertEqual(len(encode_pcm(bytes([128]) * 100)), 256)

    def test_banks(self):
        m = bytearray()
        end = arrange(m, {0: bytes([129])*14335 + bytes(1)}, [0, 0])
        self.assertEqual(m[16382:16384], bytes([64,1]))
        self.assertEqual(m[0x700:0x703], m[0x703:0x706])
        self.assertEqual(end,16386)
        self.assertEqual(len(m), 262144)

    def test_invalid_stream(self):
        for buf in [b"",bytes([0,0]),bytes([129]),bytes([1,1,0]),bytes([64,0]),bytes([128,0])]:
            with self.assertRaises(ValueError):
                arrange(bytearray(), {0:buf}, [0])
        with self.assertRaises(ValueError):
            arrange(bytearray(), {}, [1])

    def test_limits(self):
        with self.assertRaises(ValueError):
            arrange(bytearray(2049), {}, [])
        with self.assertRaises(ValueError):
            arrange(bytearray(), {0:bytes(1)}, [0]*22)
        with self.assertRaises(ValueError):
            arrange(bytearray(), {0:b"\x03\x11"}, [0])

if __name__ == "__main__":
    unittest.main()
