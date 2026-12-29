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
