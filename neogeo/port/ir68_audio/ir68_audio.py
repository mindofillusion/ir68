def effect_bank(driver, effects):
    """Construit M1 et le début de V1 depuis des blocs ADPCM-A déjà encodés.

    Les commandes 32..60 suivent l'ordre des blocs. Les entrées inutilisées
    sont mises à zéro. Le reste de M1 est conservé, y compris au-delà de 2 Kio.
    """
    import struct
    m1 = bytearray(driver)
    m1.extend(bytes(max(0, 0x800 - len(m1))))
    m1[0x740:0x740 + 29 * 4] = bytes(29 * 4)
    v1 = bytearray()
    for i, block in enumerate(effects):
        if i >= 29:
            raise ValueError("29 effets maximum")
        if not isinstance(block, (bytes, bytearray)) or not block or len(block) % 256:
            raise ValueError("effet vide ou non aligné sur 256 octets")
        if len(v1) + len(block) > 0x80000:
            raise ValueError("zone ADPCM-A dépassée")
        start = len(v1) // 256
        v1.extend(block)
        struct.pack_into('<HH', m1, 0x740 + i * 4, start, len(v1) // 256 - 1)
    return bytes(m1), bytes(v1)


def encode_pcm(data):
 # ADPCM-A, 12 bits signés. Interpolation du PCM 7042 Hz au pas du YM.
 steps=[16,17,19,21,23,25,28,31,34,37,41,45,50,55,60,66,73,80,88,97,107,118,130,143,157,173,190,209,230,253,279,307,337,371,408,449,494,544,598,658,724,796,876,963,1060,1166,1282,1411,1552]
 buf=bytearray();idx=0;pred=0
 src=data+bytes([128,128])
 n=round(len(data)*8000000/(432*7042))
 for k in range((n+511)&~511):
  j,r=divmod(k*432*7042,8000000)
  goal=0 if k>=n else ((src[j]-128)*13+round((src[j+1]-src[j])*13*r/8000000))
  step=steps[idx];delta=goal-pred
  mag=min(7,4*abs(delta)//step)
  direction=-1 if delta<0 else 1
  while mag and abs(pred+direction*((2*mag+1)*step//8))>=2048:mag-=1
  pred+=direction*((2*mag+1)*step//8)
  idx=min(48,max(0,idx+(-1,-1,-1,-1,2,5,7,9)[mag]))
  val=mag+(8 if direction<0 else 0)
  if k&1:buf[-1]|=val
  else:buf.append(val<<4)
 return buf
