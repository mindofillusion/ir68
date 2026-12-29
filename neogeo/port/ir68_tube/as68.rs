//! Adaptateur optionnel IR68_AS pour LLVM 19. Les registres d'adresse
//! n'acceptent ni ANDI ni EXT. MOVEM préserve les indicateurs du calcul.
//! Ce passage reste isolé des autres projets.
use std::{env, fs, path::Path, process::Command};
fn lower(s: &str) -> (String, usize) {
    let mut out = String::new();
    let mut n = 0;
    for line in s.lines() {
        let mut op = line.split_whitespace();
        let code = match op.next() {
            Some("and.l") if op.next() == Some("#65535,") => Some("and.l #65535,%d0"),
            Some("ext.l") => Some("ext.l %d0"),
            _ => None,
        };
        if let (Some(inst), Some(reg), None) = (code, op.next(), op.next()) {
            if matches!(reg, "%a0" | "%a1" | "%a2" | "%a3" | "%a4" | "%a5" | "%a6") {
                out.push_str(&format!(" movem.l %d0,-(%sp)\n move.l {reg},%d0\n {inst}\n movea.l %d0,{reg}\n movem.l (%sp)+,%d0\n"));
                n += 1;
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    (out, n)
}
// SUB suivi de copies dont au moins une écrit CCR. BCS/BCC ne
// peuvent jamais consommer la retenue d'un MOVE (toujours nulle).
// Prendre la décision avant les copies, sur les deux chemins.
fn carry(src: &str) -> String {
    let lines: Vec<_> = src.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        out.push_str(l);
        out.push('\n');
        i += 1;
        if !l.trim_start().starts_with("sub.l") {
            continue;
        }
        let mut j = i;
        let mut writes = false;
        while j < lines.len() {
            let mut a = lines[j].split_whitespace();
            match a.next() {
                Some("movem.l") => {}
                Some("move.w" | "move.l" | "move.b" | "moveq") => {
                    writes |= lines[j].contains(", %d");
                }
                _ => break,
            }
            j += 1;
        }
        if !writes || j == lines.len() {
            continue;
        }
        let mut a = lines[j].split_whitespace();
        if let (Some(b @ ("bcs" | "bcc")), Some(to)) = (a.next(), a.next()) {
            assert!(to.starts_with(".LBB"));
            let copies = lines[i..j].join("\n");
            out.push_str(&format!(" {b} .Lcarry{i}\n{copies}\n bra .Ldone{i}\n.Lcarry{i}:\n{copies}\n bra {to}\n.Ldone{i}:\n"));
            i = j + 1;
        }
    }
    out
}
#[test]
fn keep_carry() {
    let s = " sub.l #9, %d1\n move.w %d5, %d4\n movem.l (68,%sp), %d3\n bcs .LBB6_137\n";
    let v = carry(s);
    assert_eq!(v.matches("move.w").count(), 2);
    assert!(v.find("bcs") < v.find("move.w"));
    assert_eq!(carry(&s.replace("bcs", "beq")), s.replace("bcs", "beq"));
}
fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let p = Path::new(args.last().unwrap());
    assert_eq!(p.file_name().unwrap(), "guard.s");
    let (src, n) = lower(&carry(&fs::read_to_string(p).unwrap()));
    eprintln!("IR68_AS · {n} conversions de registres");
    fs::write(
        p.parent().unwrap().parent().unwrap().join("assembled.s"),
        &src,
    )
    .unwrap();
    fs::write(p, src).unwrap();
    let status = Command::new("tmp/ir68-as/usr/bin/m68k-linux-gnu-as")
        .args(args)
        .status()
        .unwrap();
    std::process::exit(status.code().unwrap_or(1));
}
#[test]
fn scope() {
    let s = " and.l #65535, %d0\n and.l #32767, %a0\n ext.l %d1\n";
    assert_eq!(lower(s), (s.into(), 0));
    let (s, n) = lower(" ext.l %a0\n and.l #65535, %a4\n");
    assert_eq!(n, 2);
    assert_eq!(lower(&s).1, 0);
}
