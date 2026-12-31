//! Écritures SCB1 par colonne. Conserver un cache distinct par page physique.
//! Les valeurs sont celles effectivement envoyées, sans bit privé de format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attributes {
    pub first: u16,
    pub body: u16,
    pub last: u16,
}

impl Attributes {
    pub const fn uniform(word: u16) -> Self {
        Self { first: word, body: word, last: word }
    }
}

#[derive(Clone, Copy)]
pub struct Column {
    rows: u16,
    attrs: Attributes,
}

impl Column {
    pub const fn new() -> Self {
        Self { rows: 0, attrs: Attributes::uniform(0) }
    }

    pub fn invalidate(&mut self) { self.rows = 0; }

    /// Positionner le port sur le premier numéro de tuile avant l'appel.
    /// Renvoie le nombre de mots de données, ou None pour un format invalide.
    /// Les attributs incluent palette, retournement, animation et bits hauts.
    #[inline(always)]
    pub fn write(&mut self, rows: u16, attrs: Attributes, mut tile: impl FnMut(u16) -> u16,
                 mut stride: impl FnMut(u16), mut data: impl FnMut(u16)) -> Option<u16> {
        if rows == 0 || rows > 32 { return None; }
        if self.rows == rows && self.attrs == attrs {
            stride(2);
            for i in 0..rows { data(tile(i)); }
            stride(1);
            Some(rows)
        } else {
            stride(1);
            for i in 0..rows {
                data(tile(i));
                data(if i == 0 { attrs.first } else if i + 1 == rows { attrs.last } else { attrs.body });
            }
            self.rows = rows;
            self.attrs = attrs;
            Some(rows * 2)
        }
    }
}
