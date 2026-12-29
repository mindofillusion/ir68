"""Éditeur de liens statique pour les objets ELF32 m68k big-endian produits par rustc."""
import struct


def need(test, why):
    if not test:
        raise ValueError(why)


def align(x, a):
    a = max(a, 2)
    need(a & (a-1) == 0, 'alignement')
    return (x+a-1) & -a


def fits(value, width, relative):
    bits = 8 * width
    # Les constantes absolues acceptent aussi les motifs binaires non signés.
    limit = 1 << (bits-1)
    return -limit <= value < (limit if relative else 2*limit)


def absolute_word(value):
    """Adresse physique 24 bits, ou sa forme étendue avec signe."""
    if -32768 <= value <= 32767 or 0xff8000 <= value <= 0xffffff or 0xffff8000 <= value <= 0xffffffff:
        return value & 0xffff
    raise ValueError(f'adresse {value:#x} non représentable en absolu court')


def link(raw):
    need(raw[:6] == b'\x7fELF\x01\x02' and raw[16:20] == b'\0\1\0\4',
         'objet ELF m68k relogeable attendu')
    off = struct.unpack_from('>I', raw, 32)[0]
    stride, n, idx = struct.unpack_from('>3H', raw, 46)
    need(stride == 40 and idx < n and off + n*stride <= len(raw), 'table des sections')
    sh = [struct.unpack_from('>10I', raw, off+i*stride) for i in range(n)]

    def read(i):
        s = sh[i]
        b = raw[s[4]:s[4]+s[5]]
        need(len(b) == s[5], 'section tronquée')
        return b

    def string(tab, offset):
        return tab[offset:tab.index(b'\0', offset)].decode()

    strings = read(idx)
    names = [string(strings, s[0]) for s in sh]
    blocks = {}
    for i, (_, kind, flags, _, _, size, _, _, _, _) in enumerate(sh):
        if not flags & 2 or not size:
            continue
        need(kind in (1, 8) and not flags & 0x400, 'section non gérée '+names[i])
        need(size < 0x100000, 'section trop grande')
        blocks[i] = bytearray(size) if kind == 8 else bytearray(read(i))

    # Un marqueur est une déclaration explicite du producteur de l'objet.
    # Une donnée PC-relative peut avoir les mêmes octets qu'une branche.
    fixed = {'ir68_mul16': 0x800, '__mulsi3': 0x810, 'memset': 0x780,
             'memcpy': 0x7c0, 'ir68_bound3d': 0x8c0, 'ir68_line3d': 0x900}
    symbols, exports, markers = {}, {}, {}
    for i, s in enumerate(sh):
        if s[1] != 2:
            continue
        strings = read(s[6])
        for k, (q, v, length, info, vis, sect) in enumerate(struct.iter_unpack('>IIIBBH', read(i))):
            name = string(strings, q)
            if sect in blocks:
                need(v+length <= len(blocks[sect]), name)
                sym = (sect, v)
                if name.startswith(('__ir68_branch_', '__ir68_absw_')):
                    branch = name.startswith('__ir68_branch_')
                    need(v % 2 == 0 and v+2 <= len(blocks[sect]), 'position '+name)
                    if branch:
                        need(sh[sect][2] & 5 == 4 and sh[sect][1] == 1, 'code ROM attendu '+name)
                    field = (sect, v)
                    need(field not in markers, 'marqueur double '+name)
                    markers[field] = (name, branch)
                elif name:
                    exports[name] = sym
            elif sect == 0xfff1:
                sym = (None, v)
            elif sect == 0 and name in fixed:
                exports[name] = sym = (None, fixed[name])
            elif sect == 0 and name:
                raise ValueError('symbole externe non résolu '+name)
            else:
                continue
            symbols[i, k] = sym

    relocs = []
    fields = set()
    for i, s in enumerate(sh):
        dest = s[7]
        if dest not in blocks or s[1] not in (4, 9):
            continue
        need(s[1] == 4, 'relocalisations REL non gérées')
        for p, inf, add in struct.iter_unpack('>IIi', read(i)):
            symbol, kind = (s[6], inf >> 8), inf & 255
            if kind == 0:
                continue
            need(1 <= kind <= 6 and symbol in symbols, ('relocalisation', kind, symbol))
            width = (4, 2, 1)[(kind-1) % 3]
            site = f'{names[dest]}+{p:#x} R_68K({kind})'
            need(p+width <= len(blocks[dest]), 'débordement de relocalisation '+site)
            for pos in range(p, p+width):
                need((dest, pos) not in fields, 'relocalisations superposées '+site)
                fields.add((dest, pos))
            mark = markers.pop((dest, p-width if kind in (5, 6) else p), None)
            if mark:
                name, branch = mark
                need((kind in (5, 6) if branch else kind == 2), 'type de relocalisation '+name)
                if branch:
                    op = p-width
                    opcode = int.from_bytes(blocks[dest][op:op+2], 'big')
                    if width == 1:
                        need(opcode >> 12 == 6, 'opcode Bcc/BRA/BSR court attendu '+name)
                        # R_68K_PC8 est relatif au champ. Le PC pointe un octet plus loin.
                        add += 1
                    else:
                        need(opcode & 0xf0ff == 0x6000 or opcode & 0xf0f8 == 0x50c8,
                             'opcode Bcc/BRA/BSR/DBcc mot attendu '+name)
            sect, offset = symbols[symbol]
            relocs.append((dest, p, kind, width, (sect, offset+add), mark, site))
    need(not markers, 'marqueur sans relocalisation '+str(list(markers.values())))
    for d, p, _, width, _, mark, site in relocs:
        if mark and mark[1]:
            need(all((d, k) not in fields for k in range(p-width, p)), 'opcode relocalisé '+site)

    # Une section conserve tous ses offsets internes. Sa réserve éventuelle
    # commence après ses octets et un BRA.W qui saute les JMP absolus.
    pools, redirected = {}, set()
    passes = 0

    def address(sym):
        sect, value = sym
        return value if sect is None else addr[sect]+value

    while True:
        passes += 1
        rom, ram = 0x1000, 0x101000
        addr = {}
        for i, b in blocks.items():
            if sh[i][2] & 1:
                addr[i] = align(ram, sh[i][8])
                ram = addr[i]+len(b)
            else:
                addr[i] = align(rom, sh[i][8])
                rom = addr[i]+len(b)
                if i in pools:
                    rom += 4 + 6*len(pools[i])
        need(rom < 0x100000 and ram <= 0x10d000, 'dépassement ROM/RAM')
        changed = False
        for d, p, _, width, target, mark, site in relocs:
            if not mark or not mark[1]:
                continue
            delta = address(target) - (addr[d]+p-width+2)
            if not fits(delta, width, True) or (width == 1 and delta == 0):
                redirected.add((d, p))
                pool = pools.setdefault(d, {})
                if target not in pool:
                    need(len(blocks[d]) % 2 == 0, 'section de code impaire '+site)
                    pool[target] = len(blocks[d])+4+6*len(pool)
                    need(2+6*len(pool) <= 32767, 'réserve de relais pleine '+names[d])
                    changed = True
        if not changed:
            break

    extern = {name: address(sym) for name, sym in exports.items()}
    if 'ir68_line3d' in extern:
        need(ram <= 0x102000, 'tampon FIX réservé')
    report = []
    for d, p, kind, width, target, mark, site in relocs:
        value = address(target)
        relative = kind >= 4
        if mark:
            name, branch = mark
            if branch:
                need(0 <= value <= 0xfffffe and value % 2 == 0, 'cible 68000 invalide '+name)
                pc = addr[d]+p-width+2
                relay = None
                if (d, p) in redirected:
                    relay = addr[d]+pools[d][target]
                    need(fits(relay-pc, width, True) and relay != pc, 'relais hors portée '+site)
                report.append(dict(nom=name, instruction=pc-2, cible=value, relais=relay, bits=8*width))
                value = (relay if relay is not None else value) - pc
                relative = False  # PC déjà pris en compte
                need(fits(value, width, True), 'déplacement hors portée '+site)
            else:
                try:
                    value = absolute_word(value)
                except ValueError as exc:
                    raise ValueError(f'{name} {site} — {exc}') from exc
                report.append(dict(nom=name, champ=addr[d]+p, mot=value))
        if relative:
            value -= addr[d]+p
        need(fits(value, width, relative), f'{site} hors portée, valeur {value}')
        blocks[d][p:p+width] = value.to_bytes(width, 'big', signed=value < 0)

    initial, ram = align(rom, 2), align(ram, 2)
    image = bytearray(initial-0x1000+ram-0x101000)
    need(len(image) <= 0xff000, 'ROM pleine')
    for i, b in blocks.items():
        p = addr[i]
        if p >= 0x101000:
            p = initial+p-0x101000
        pos = p-0x1000
        image[pos:pos+len(b)] = b
        if i in pools:
            pool = pools[i]
            struct.pack_into('>HH', image, pos+len(b), 0x6000, 2+6*len(pool))
            for target, offset in pool.items():
                dest = address(target)
                need(0 <= dest <= 0xfffffe and dest % 2 == 0, 'cible de relais invalide')
                struct.pack_into('>HI', image, pos+offset, 0x4ef9, dest)
    for entry in ['ir68_init', 'ir68_frame']:
        need(0x1000 <= extern.get(entry, 0) < rom and extern[entry] % 2 == 0,
             'entrée '+entry+' absente ou impaire')
    meta = dict(symboles=extern, sections=[dict(nom=names[i], adresse=addr[i], octets=len(b))
                for i, b in blocks.items()], relocalisations=len(relocs), ram=ram-0x101000, initial=initial)
    if report:
        meta['placement'] = dict(passes=passes, sites=report,
                                 octets=sum(4+6*len(pool) for pool in pools.values()))
    return bytes(image), meta
