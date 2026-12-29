//! Lignes de plans de bits Amiga, bit de poids fort à gauche.
//! Les jeux fournissent les données déjà décompressées. Aucune adresse matérielle.
use crate::assets::{planes::Planes, tiles};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// Toutes les lignes d'un plan précèdent le suivant.
    Separate,
    /// Une ligne de chaque plan avant de passer à la ligne suivante.
    Interleaved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Dimensions,
    Length,
    Outside,
    Mask,
    TooManyColors,
}

/// La palette locale contient les indices source des couleurs opaques.
/// L'entrée Neo Geo zéro est réservée. La première couleur opaque a l'indice 1.
#[derive(Debug, PartialEq, Eq)]
pub struct Packed {
    pub bytes: [u8; 128],
    pub opaque: [u8; 15],
    pub count: u8,
}

pub struct Bitmap<'a> {
    bytes: &'a [u8],
    width: u16,
    height: u16,
    depth: u8,
    line_step: usize,
    plane_step: usize,
}

impl<'a> Bitmap<'a> {
    /// Pitch en octets par ligne d'un seul plan, bourrage compris.
    pub fn new(bytes: &'a [u8], width: u16, height: u16, depth: u8,
               pitch: usize, layout: Layout) -> Result<Self, Error> {
        if width == 0 || height == 0 || !(1..=8).contains(&depth)
            || pitch < (width as usize).div_ceil(8) {
            return Err(Error::Dimensions)
        }
        let block = pitch.checked_mul(height as usize).ok_or(Error::Length)?;
        if block.checked_mul(depth as usize) != Some(bytes.len()) {
            return Err(Error::Length)
        }
        let (line_step, plane_step) = match layout {
            Layout::Separate => (pitch, block),
            Layout::Interleaved => (pitch * depth as usize, pitch),
        };
        Ok(Self { bytes, width, height, depth, line_step, plane_step })
    }

    pub fn index(&self, x: u16, y: u16) -> Option<u8> {
        if x >= self.width || y >= self.height { return None }
        let start = y as usize * self.line_step + x as usize / 8;
        let mut color = 0;
        for i in 0..self.depth {
            let b = self.bytes[start + i as usize * self.plane_step];
            color |= ((b >> (7 - (x & 7))) & 1) << i;
        }
        Some(color)
    }

    /// Masque mono-plan non nul = opaque. Une clé éventuelle reste prioritaire.
    /// Les indices sont conservés sans approximation, y compris le zéro opaque.
    pub fn tile(&self, origin: [u16; 2], key: Option<u8>, mask: Option<&Bitmap<'_>>)
        -> Result<Packed, Error>
    {
        self.check_mask(mask)?;
        let mut palette=TilePalette::default();
        let data=palette.encode(origin,|x,y|self.pixel(x,y,key,mask))?;
        Ok(palette.packed(data))
    }

    fn check_mask(&self, mask:Option<&Bitmap<'_>>) -> Result<(),Error> {
        if let Some(m)=mask {
            if m.width!=self.width || m.height!=self.height || m.depth!=1 {
                return Err(Error::Mask)
            }
        }
        Ok(())
    }

    fn pixel(&self, x:u16, y:u16, key:Option<u8>, mask:Option<&Bitmap<'_>>)
        -> Result<Option<u8>,Error>
    {
        let c=self.index(x,y).ok_or(Error::Outside)?;
        if key==Some(c) || mask.is_some_and(|m|m.index(x,y)==Some(0)) {
            return Ok(None)
        }
        Ok(Some(c))
    }
}

/// Indices source conservés dans l'ordre de première apparition.
/// Une instance par groupe utilisant la même table de couleurs source.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct TilePalette {
    opaque:[u8;15],
    count:u8,
}

impl TilePalette {
    pub fn indices(&self) -> &[u8] { &self.opaque[..self.count as usize] }

    /// Convertir les indices en mots Neo Geo déjà déterminés par le projet.
    pub fn ink(&self, colors:&[u16]) -> Option<crate::assets::palette::Ink> {
        let mut words=[0;15];
        for (i,&index) in self.indices().iter().enumerate() {
            words[i]=*colors.get(index as usize)?;
        }
        crate::assets::palette::Ink::new(&words[..self.count as usize])
    }

    fn packed(self, bytes:[u8;128]) -> Packed {
        Packed { bytes, opaque:self.opaque, count:self.count }
    }

    fn encode(&mut self, origin:[u16;2],
              mut source:impl FnMut(u16,u16)->Result<Option<u8>,Error>)
        -> Result<[u8;128],Error>
    {
        let mut next=*self;
        let mut lut=[0;256];
        for (i,&color) in self.indices().iter().enumerate() {
            lut[color as usize]=(i+1) as u8;
        }
        let px=sample(origin,|x,y| {
            let Some(c)=source(x,y)? else {return Ok(0)};
            let entry=&mut lut[c as usize];
            if *entry==0 {
                *next.opaque.get_mut(next.count as usize).ok_or(Error::TooManyColors)?=c;
                next.count+=1;
                *entry=next.count;
            }
            Ok(*entry)
        })?;
        let data=tiles::sprite(&px).ok_or(Error::TooManyColors)?;
        *self=next;
        Ok(data)
    }
}

/// Composition hors ligne de poses 16 × 16. Les plans et masques peuvent
/// avoir des pas distincts. Aucune conversion des indices avant la fin.
#[derive(Clone)]
pub struct Composite {
    pixels:[Option<u8>;256],
}

impl Default for Composite {
    fn default() -> Self { Self::new() }
}

impl Composite {
    pub const fn new() -> Self { Self { pixels:[None;256] } }

    /// Copier les seuls pixels opaques. Le rectangle source entier doit être
    /// valide, même pour une destination entièrement hors de la tuile.
    pub fn blit(&mut self, src:&Bitmap<'_>, origin:[u16;2], size:[u16;2],
                dest:[i16;2], key:Option<u8>, mask:Option<&Bitmap<'_>>)
        -> Result<(),Error>
    {
        src.check_mask(mask)?;
        if size.contains(&0) { return Err(Error::Dimensions) }
        let [x,y]=origin;
        let [w,h]=size;
        if x as u32+w as u32>src.width as u32 || y as u32+h as u32>src.height as u32 {
            return Err(Error::Outside)
        }
        let [dx,dy]=dest.map(i32::from);
        for row in dy.max(0)..(dy+h as i32).min(16) {
            let sy=y+(row-dy) as u16;
            for col in dx.max(0)..(dx+w as i32).min(16) {
                let sx=x+(col-dx) as u16;
                if let Some(c)=src.pixel(sx,sy,key,mask)? {
                    self.pixels[(row*16+col) as usize]=Some(c);
                }
            }
        }
        Ok(())
    }

    /// Zéro désigne le transparent dans motif. Le décalage d'une unité
    /// conserve le noir opaque et les seize bits des mots Neo Geo.
    pub(crate) fn keys(&self, colors:&[u16]) -> Option<[u32;256]> {
        let mut data=[0;256];
        for (key,px) in data.iter_mut().zip(&self.pixels) {
            if let Some(index)=px {
                *key=u32::from(*colors.get(*index as usize)?)+1;
            }
        }
        Some(data)
    }

    /// La palette et les tuiles précédentes restent intactes sur refus.
    pub fn pack_into(&self, palette:&mut TilePalette) -> Result<[u8;128],Error> {
        palette.encode([0,0],|x,y|Ok(self.pixels[(16*y+x) as usize]))
    }

    pub fn pack(&self) -> Result<Packed,Error> {
        let mut palette=TilePalette::default();
        let data=self.pack_into(&mut palette)?;
        Ok(palette.packed(data))
    }
}

fn sample(origin: [u16; 2], mut read: impl FnMut(u16,u16) -> Result<u8,Error>)
    -> Result<[u8;256],Error>
{
    let [x,y] = origin;
    if x > u16::MAX - 15 || y > u16::MAX - 15 { return Err(Error::Outside) }
    let mut px = [0;256];
    for (i,p) in px.iter_mut().enumerate() {
        *p = read(x + (i & 15) as u16, y + (i >> 4) as u16)?;
    }
    Ok(px)
}

/// Ancien format à palette fixe, indices inchangés.
pub fn sprite_from_planes(src: &Planes<'_>, x: u16, y: u16) -> Option<[u8;128]> {
    let px = sample([x,y], |x,y| src.index(x,y).ok_or(Error::Outside)).ok()?;
    tiles::sprite(&px)
}

/// Lecture d'un plan en plusieurs bandes. Chaque bande reprend à offset.
/// Le pas d'une ligne vaut fetched + modulo, en octets, même si ce pas est
/// nul ou négatif. Les lignes sont recopiées dans le plan fourni à Bitmap.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub offset: usize,
    pub rows: u16,
    pub modulo: i16,
}

pub fn gather_plane(src: &[u8], fetched: usize, strips: &[Strip],
                    dst: &mut [u8]) -> Result<(), Error> {
    if fetched == 0 || strips.is_empty() { return Err(Error::Dimensions) }
    // Vérifier les extrémités avant toute écriture. Dans chaque bande
    // les adresses sont monotones, les lignes intermédiaires sont donc valides.
    let mut total = 0usize;
    let width = isize::try_from(fetched).map_err(|_| Error::Length)?;
    for s in strips {
        if s.rows == 0 { return Err(Error::Dimensions) }
        let step = width.checked_add(s.modulo as isize).ok_or(Error::Length)?;
        let delta = step.checked_mul((s.rows - 1) as isize).ok_or(Error::Length)?;
        let last = s.offset.checked_add_signed(delta).ok_or(Error::Outside)?;
        if s.offset.max(last).checked_add(fetched).ok_or(Error::Length)? > src.len() {
            return Err(Error::Outside)
        }
        total = total.checked_add(fetched.checked_mul(s.rows as usize)
            .ok_or(Error::Length)?).ok_or(Error::Length)?;
    }
    if total != dst.len() { return Err(Error::Length) }
    let mut out = 0;
    for s in strips {
        let step = width + s.modulo as isize;
        for i in 0..s.rows {
            let at = s.offset.wrapping_add_signed(step * i as isize);
            dst[out..out+fetched].copy_from_slice(&src[at..at+fetched]);
            out += fetched;
        }
    }
    Ok(())
}

