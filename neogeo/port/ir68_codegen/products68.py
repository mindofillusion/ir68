"""Ordonnancement des produits de lower et coût nominal du MC68000."""
import re
from lower import Keep, narrow, plain_products, right, scalar_terms


def schedule(terms, shift, short):
    """D0 reçoit le premier terme, D1 le second. Aucun registre à sauver."""
    notes = []
    code = []
    shared = set()
    if len(terms) == 2:
        shared = set(terms[0][:2]).intersection(terms[1][:2])
    if shared:
        # Conserver le facteur jusqu'à sa dernière lecture. Le produit
        # qui écrase ce facteur est évalué en dernier, même pour SUB.
        common = min(shared)
        other = [b if a == common else a for a, b, _ in terms]
        last = 1 if other[1] == common else 0
        first = 1-last
        code.append(f'move.w {common}(sp),d{last}')
        if other[first] == common:
            code.append(f'move.w d{last},d{first}')
        else:
            code.append(f'move.w {other[first]}(sp),d{first}')
        code.append(f'muls.w d{last},d{first}')
        src = f'd{last}' if other[last] == common else f'{other[last]}(sp)'
        code.append(f'muls.w {src},d{last}')
        notes.append('shared-factor')
    else:
        for i, (a, b, _) in enumerate(terms):
            code.append(f'move.w {a}(sp),d{i}')
            src = f'{b}(sp)'
            if a == b:
                src = f'd{i}'
                notes.append('square')
            code.append(f'muls.w {src},d{i}')
    if len(terms) == 2:
        code.append(('add' if terms[1][2] > 0 else 'sub')+'.l d1,d0')

    if short and 9 <= shift < 12:
        code += [f'lsl.l #{16-shift},d0', 'swap d0', 'ext.l d0']
        notes.append('extract-word')
    elif not short and shift >= 16:
        code += ['swap d0'] + right('d0', shift-16, 'w') + ['ext.l d0']
        notes.append('signed-high')
    elif short:
        code += narrow('d0', shift) + ['ext.l d0']
    else:
        code += right('d0', shift)
    return code + ['rts'], notes


# Encodages limités aux instructions de ce générateur. Vérifier le binaire
# effectivement produit avant d'attribuer des cycles au noyau.
_FIXED = {
    'add.l d1,d0': (0xd081, 8), 'sub.l d1,d0': (0x9081, 8),
    'add.l d0,d0': (0xd080, 8), 'swap d0': (0x4840, 4),
    'ext.l d0': (0x48c0, 4), 'rts': (0x4e75, 16),
}


def metrics(lines):
    words = []
    clocks = products = reads = 0
    regs = set()
    for line in lines:
        regs.update(re.findall(r'\bd[01]\b', line))
        if line in _FIXED:
            op, ticks = _FIXED[line]
            words.append(op)
            clocks += ticks
        elif m := re.fullmatch(r'(move|muls)\.w (?:(6|10|14|18)\(sp\)|d([01])),d([01])', line):
            operation, disp, reg, dst = m.groups()
            multiply = operation == 'muls'
            op = (0xc1c0 if multiply else 0x3000) | (int(dst) << 9)
            words.append(op | (0x2f if disp else int(reg)))
            clocks += 38 if multiply else 4
            products += int(multiply)
            if disp:
                words.append(int(disp))
                clocks += 8
                reads += 1
        elif m := re.fullmatch(r'(asr\.l|lsl\.l|asr\.w) #([1-8]),d0', line):
            mnemonic, amount = m[1], int(m[2])
            op = {'asr.l': 0xe080, 'lsl.l': 0xe188, 'asr.w': 0xe040}[mnemonic]
            words.append(op | ((amount % 8) << 9))
            clocks += (6 if mnemonic.endswith('.w') else 8) + 2*amount
        else:
            raise Keep()
    # MULS.W ajoute deux cycles par transition dans le multiplicateur,
    # de zéro à seize. Le temps d'accès d16(SP) est déjà compté.
    return (b''.join(w.to_bytes(2, 'big') for w in words),
            dict(bytes=2*len(words), instructions=len(lines), cycles_min=clocks,
                 cycles_max=clocks+32*products, argument_reads=reads,
                 registers=sorted(regs), local_stack_bytes=0))


def select(function, allocate):
    terms, shift, short = scalar_terms(function, expand=allocate)
    base = plain_products(terms, shift, short)
    baseline, before = metrics(base)
    code, notes = schedule(terms, shift, short) if allocate else (base, [])
    expected, after = metrics(code)
    if any(after[k] > before[k] for k in ('bytes', 'cycles_max', 'cycles_min')):
        code, notes, expected, after = base, [], baseline, before
    return code, expected, dict(cpu='MC68000', model='nominal', rules=notes,
                                plain=before, selected=after)
