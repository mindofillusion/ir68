from pathlib import Path
s=Path('port/audio68/driver/audio68.asm').read_text()
# Conserver l'initialisation, la NMI, les acquittements, le cache et le générateur d'effets.
s=s[:s.index('\nseq:')]+s[s.index('\ncached:'):s.index('\nlayers:')]+s[s.index('\nhiss:'):s.index('    defs 0800h-$')]
s=s.replace('026c6h','026bbh').replace('cp (music_end-music)/256','cp 1').replace('    ld (songid),a','    ld hl,events\n    ld (pointer),hl\n    ld (songid),a').replace('resume_track:\n    xor a\n    ld (remain),a\n    inc a','resume_track:\n    ld a,1').replace('    ld (position),a\n    call mute_song','    ld (position),a\n    ld (remain),a\n    call mute_song')
s=s.replace('    incbin "drums.bin"','    db 1,63,8,157,9,93,10,93,11,157,255')
s+=Path('port/audio68/driver/sequence.asm').read_text()
s=s.replace('select_song:\n    cp 1','select_song:\n    cp 2').replace('    ld hl,events\n    ld (pointer),hl','    ld hl,events\n    or a\n    jr z,chosen33\n    ld hl,danube\nchosen33:\n    ld (pointer),hl')
if __name__ == '__main__':
    Path('orbite/player.asm').write_text(s)
