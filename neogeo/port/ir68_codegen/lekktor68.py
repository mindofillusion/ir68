"""Couverture .lekktor pour IR68. Un profil de fréquence ne ferme jamais un domaine."""
from functools import lru_cache
from hashlib import sha256
import struct


def counts(path, size):
    """Compteurs 68000, dans l'ordre des identifiants, sans en-tête."""
    data = path.read_bytes()
    if len(data) != 4 * size:
        raise ValueError(f"{size} compteurs de 32 bits attendus")
    return struct.unpack(f">{size}I", data)


def splits(weights, first, last):
    """Arbre alphabétique de coût pondéré minimal à profondeur bornée.

    Les poids correspondent aux résultats 1..n. Un poids nul garde sa feuille.
    À coût égal, préférer la coupure de la dichotomie d'origine.
    """
    if not 1 <= first <= last <= len(weights) <= 127:
        raise ValueError("Intervalle de rayons invalide")
    sums = [0]
    for w in weights:
        if type(w) is not int or w < 0:
            raise ValueError("Fréquence invalide")
        sums.append(sums[-1] + w)

    # Les résultats hors fenêtre aboutissent à ses deux extrémités.
    sums[first-1] = 0
    sums[last] = sums[-1]

    @lru_cache(None)
    def solve(lo, hi, depth):
        if lo == hi:
            return 0, lo
        capacity = 1 << (depth - 1)
        center = (lo + hi) // 2
        # Chacun des deux sous-arbres doit tenir dans la profondeur restante.
        best = min((solve(lo, k, depth-1)[0] + solve(k+1, hi, depth-1)[0],
                    abs(k-center), k)
                   for k in range(max(lo, hi-capacity), min(hi, lo+capacity)))
        return sums[hi] - sums[lo-1] + best[0], best[2]

    result = {}
    def walk(lo, hi, depth):
        if lo < hi:
            _, mid = solve(lo, hi, depth)
            result[lo, hi] = mid
            walk(lo, mid, depth-1)
            walk(mid+1, hi, depth-1)
    walk(first, last, (last-first).bit_length())
    return result


def rust_plan(table=None, profile=None, record=False):
    """Sélecteurs u8. Seuls les octets du tableau inclus autorisent l'élagage."""
    if record and profile is not None:
        raise ValueError("Séparer la collecte et l'utilisation du profil")
    data = None if table is None else table.read_bytes()
    if data is not None and not data:
        raise ValueError("Table de sélecteurs vide")
    freq = None if profile is None else counts(profile, 256)
    tags = sorted(set(data)) if data is not None else list(range(256))
    seen = [] if freq is None else [i for i, n in enumerate(freq) if n]
    # Un profil étranger ne peut pas faire disparaître un sélecteur.
    if data is not None and not set(seen).issubset(tags):
        raise ValueError("Profil incompatible avec la table")
    hot = sorted(seen, key=lambda i: (-freq[i], i))
    report = dict(closed=data is not None, recording=record, tags=tags,
                  observed=seen, order=hot, sha256=None if data is None else sha256(data).hexdigest())
    flags = []
    if data is not None:
        flags.append("ir68_closed")
        flags.extend(f'ir68_tag="{tag}"' for tag in tags)
    if record:
        flags.append("ir68_record")
    # Le code utilisateur lit exactement les mêmes octets que le compilateur.
    # Aucun nom ou chemin du fichier d'entrée n'est injecté dans le Rust.
    src = "pub const HOT: &[u8] = &" + str(hot) + ";\n"
    if data is not None:
        src += f"pub static SELECTORS: [u8; {len(data)}] = {list(data)};\n"
    if record:
        src += """#[inline(always)]
pub fn hit(counters: &mut [u32; 256], tag: u8) {
    let count = &mut counters[tag as usize];
    *count = count.saturating_add(1);
}
"""
    return flags, src, report


def configure(table, profile, record, work):
    flags, code, info = rust_plan(table, profile, record)
    include = work / "lekktor.rs"
    include.write_text(code, encoding="utf-8")
    return [arg for flag in flags for arg in ("--cfg", flag)], str(include.resolve()), info
